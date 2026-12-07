# Consulting Subpath Preset Reference (`f10/presets/consulting`)

Browser-safe subpath preset layered on public `"f10"` exports. Document, page, grid, structural-body (`hero`, `toc`), and atom builders emit plain `DocumentSpec` / `PageSpec` / `NodeSpec` IR (chrome constructors and `module` return frozen descriptors lowered by `page` / `slideGrid`), allowing raw `"f10"` primitives in page bodies, `page.top`, module bodies/footers, and `exhibitFrame.body` (`page.bottom` accepts only `footer(...)` or `disclaimer(...)` descriptors).

## 1. Subpath Exports & Top-Level Symbols

Package subpath exports:

- `f10/presets/consulting` — main ESM barrel (not re-exported from `"f10"` or `"f10/node"`; loads canonical theme JSON via `with { type: "json" }` import attributes).
- `f10/presets/consulting/themes/consulting-16x9-light.json`
- `f10/presets/consulting/themes/consulting-16x9-dark.json`
- `f10/presets/consulting/themes/consulting-4x5-light.json`
- `f10/presets/consulting/themes/consulting-4x5-dark.json`

Top-level runtime exports (`16`):

- Factory: `createConsulting(format?: "16:9" | "4:5"): ConsultingKit` (default `"16:9"`). Returns a cached, frozen, `this`-free kit safe to destructure. Builders are exposed only on the kit (no standalone builder exports and no per-call `format` options).
- Profile & token constants / helpers: `CONSULTING_FORMATS`, `resolveFormatProfile(format?)`, `CONSULTING_COLOR_TOKENS` (`26`), `CONSULTING_TEXT_STYLES` (`40`), `CONSULTING_TABLE_STYLES` (`2`).
- Theme constants / helpers: `CONSULTING_LIGHT_16X9`, `CONSULTING_DARK_16X9`, `CONSULTING_LIGHT_4X5`, `CONSULTING_DARK_4X5`, `CONSULTING_LIGHT_COLORS`, `CONSULTING_DARK_COLORS`, `consultingThemes(format?)` (`{ light, dark }`).
- Text helpers: `upper(s)`, `applyFinancialTextRules(s)`, `applyFinancialInlines(input)`.

## 2. Format Profiles (`16:9` vs `4:5`)

Lengths in `pt` unless noted:

| Field                                   |     `16:9`      |      `4:5`      | Notes                                                                                              |
| :-------------------------------------- | :-------------: | :-------------: | :------------------------------------------------------------------------------------------------- |
| `pageWidth` x `pageHeight`              |   `960 x 540`   |   `540 x 675`   | Default `DocumentSpec` page size                                                                   |
| `padX`                                  |      `30`       |      `36`       | Left/right page chrome inset                                                                       |
| `bodyWidth`                             |      `900`      |      `468`      | `pageWidth - 2 * padX`                                                                             |
| `topBand` / `botBand`                   |  `25.5` / `42`  |   `36` / `48`   | Fixed header/footer chrome heights                                                                 |
| `containerHeight`                       |     `472.5`     |      `591`      | `pageHeight - topBand - botBand` (full unheaded body)                                              |
| `titleBand`                             |     `85.5`      |      `150`      | Fixed header height under `titleBand: "fixed"` (body gets `387` / `441pt`)                         |
| `gridCols` x `gridRows`                 |    `12 x 6`     |    `12 x 6`     | Default `slideGrid` dimensions (`1..=64` allowed; unitless)                                        |
| `hairlineWeight` / `chromeRuleWeight`   | `0.5` / `0.75`  | `0.5` / `0.75`  | Default grid divider / top-bottom chrome rules                                                     |
| `dividedInsetX` / `dividedInsetY`       |  `16.5` / `15`  |  `16.5` / `15`  | Neighbor-facing default inset on unfilled/unthemed modules (applied regardless of `dividers`)      |
| `tintedCardPadding`                     |      `12`       |      `12`       | Uniform default padding for filled/themed modules                                                  |
| `floorInset`                            |      `4.5`      |      `4.5`      | Default bottom inset for unfilled/unthemed modules on the bottom grid edge with no bottom neighbor |
| `edgeTop` / `cardFooterMinGap`          |    `3` / `9`    |    `3` / `9`    | Default top inset when a module has no top neighbor / min gap above module footer                  |
| `edgeLeft` / `edgeRight` / `edgeBottom` | `0` / `0` / `0` | `0` / `0` / `0` | Default non-neighbor left, right, and non-bottom-edge bottom insets                                |
| `heroMetaLayout`                        |     `"row"`     |    `"stack"`    | Layout of `hero({ meta })` items                                                                   |

Also exposes `format` (`"16:9" | "4:5"`) and nested structs on `kit.profile`: `insets` (incl. `heroTop`: `36` / `48`), `gaps` (incl. `eyebrowToTitle`: `3` / `4`, `exhibitHeader`: `2` / `2.5`, `exhibitBody`: `7.5` / `9`, `moduleBody`: `7.5` / `9.5`, `listItem`: `7.5` / `6.5`, `tocCol`: `10.5` / `10.5`, `tocColumns`: `18` / `18`), `listMarker` (indents `square`/`disc` `9`/`14`, `dash` `11`/`16`, `number` `18`/`28`, `subIndent` `12`/`18`; sizes `square`/`disc` `2.75`/`4`, `dash` `5x0.9`/`7x1.2`), and `maxWidths`. Default `4:5` typography targets large, carousel-legible spreads (`body` `18/24.5pt`, `kpiValue` `32/36pt`, `slideTitle` `28/30.75pt`, `titleBand` `150pt` across `468pt` body width); for denser portrait briefs/tearsheets, tighten copy per page or override text styles via `extendTheme()`.

## 3. ConsultingKit Members (`3` Properties + `17` Builders)

```ts
const c = createConsulting("16:9"); // or destructure: const { format, profile, themes, document, page, ... } = c;
```

- Readonly properties:
  - `format: ConsultingFormat` (`"16:9" | "4:5"`)
  - `profile: ConsultingFormatProfile`
  - `themes: { readonly light: ThemeSpec; readonly dark: ThemeSpec }`

### Document & Page

- `document({ metadata?, themes?, defaultTheme?, pages })`: Always sets `defaultPageSize` from `profile` (no override option); pre-populates `{ light, dark }` from `consultingThemes(format)` and merges optional `themes` on top (skipping `undefined` entries). `defaultTheme` defaults to `"light"`.
- `page(options?: ConsultingPageOptions, body?: Maybe<NodeSpec>)`:
  - `options`: `{ id?, size?, fill?, pageNumber?, bookmark?, theme?, top?, bottom?, eyebrow?, title?, lead?, titleBand?, label? }` (`label` attaches to the root padding `box`). Omitting `top` or `bottom` still reserves empty unlabeled fixed `topBand` / `botBand` spacer height without a horizontal rule. Active chrome bands carry static diagnostic `label`s (`chrome-top`, `chrome-header` on both `"fixed"` and `"auto"`, `chrome-footer`, `chrome-disclaimer`) for automatic `ancestorLabel` attribution (note: labeled chrome boxes stay uncollapsed under `wrappers: "collapsed"` and draw slate label pills in `--debug`; `"auto"` header `ancestorLabel` covers intra-header diagnostics like horizontal `OVERFLOW`/`MISSING_GLYPH`, whereas tall `"auto"` titles overflow the page root `stack`; a child's own `label` still takes precedence). Overriding `size` keeps fixed profile chrome (`padX`, `topBand`, `botBand`, fixed `titleBand`) while placing `body` in `flex(1, ...)`, so `body` scales automatically to the remaining page height and width.
  - Defaults `fill` to `"canvas"` (e.g. built-in `theme: "dark"` paints `#171717` unless overridden via `document({ themes })`).
  - `eyebrow` (rendered in `tracker` style, `"secondary"` color), `lead`, and `titleBand` (`"fixed"` default | `"auto"`, which adds `titleBelow` `7.5`/`10pt` spacer) each require `title` (`INVALID_VALUE` if passed without `title`). Unheaded pages receive the full `containerHeight`.
  - `top: { left?, right? }` (must specify at least `left` or `right`; emits `0.75pt solid borderStrong` bottom rule): every `left` variant (`branding(...)`, `tracker(...)`, or raw `NodeSpec`) sits inside `flex(1, ...)` (raw `NodeSpec` is additionally wrapped in `box({ align: "start", valign: "end" })`; `left` rejects `sticker`). `right` accepts `sticker(...)` (or raw `{ type: "sticker", runs }`, validated at `top.right.runs`) or any raw `NodeSpec` (rejects `branding`/`tracker`).
  - `bottom`: `footer({ source?, pageNumber? })` (at least one required; `0.75pt solid borderStrong` top rule; `pageNumber`: `"page" | "pageOfTotal"`, using `" / "`) or `disclaimer(runs)` (no top rule; rejects raw `NodeSpec`).

### Chrome Constructors

- `branding(title, subtitle?)` / `branding({ title?, subtitle? })` — positional form requires `title`; object form requires at least one of `title` or `subtitle` (non-empty, not whitespace-only strings).
- `tracker(label)` — non-empty, not whitespace-only string label.
- `sticker(runs: InlinesInput)` — returns frozen `StickerChrome` (`{ type: "sticker", runs: readonly InlineSpec[] }`, matching `DisclaimerChrome`; non-empty content required at `sticker.runs`, counting `pageNumber`/`totalPages`/`pageRef` as content). Text runs uppercase before `applyFinancialTextRules()` on render without altering `link.href`, `pageNumber`, `totalPages`, `pageRef.targetId`, or `span.style`.
- `source(cite)` / `source({ note?, cite, noteLabel?, sourceLabel? })` — defaults `noteLabel: "Note:"`, `sourceLabel: "Source:"`. `noteLabel` requires `note` (`INVALID_VALUE`). Both `cite` and `note` must be non-empty `InlinesInput`.
- `footer({ source?, pageNumber? })` / `disclaimer(runs)` (`disclaimer` requires non-empty `runs`).

### `slideGrid` & `module`

```ts
c.slideGrid(modules)
c.slideGrid({ cols?, rows?, flow?, dividers?, hairline?, label? }, modules)
c.module(options: ModuleOptions, body?: Maybe<FlexChildInput> | readonly Maybe<FlexChildInput>[])
```

- `slideGrid` returns a core `grid` directly (`colGap: 0`, `rowGap: 0`). Defaults: `cols = 12`, `rows = 6` (each integer `1..=64`), `flow = "row"` (`"row" | "col"`), `dividers = "both"` (`"both" | "vertical" | "horizontal" | "none"`), `hairline = { weight: 0.5, color: "borderLight" }` (`{ weight?, color?, style? }`). `modules` must be non-empty after `Maybe` stripping. Span/bounds/collision/packing failures throw `INVALID_GRID` (syntax/range errors throw `INVALID_VALUE`).
- `ModuleOptions`: `{ span?, col?, row?, tag?, title?, subtitle?, footer?, gap?, fill?, theme?, padding?, label? }`.
  - `span`: `"WxH"` (positive integers without leading zeros, e.g. `"6x3"`) or `{ colSpan, rowSpan }`. When omitted, defaults to `{ colSpan: cols, rowSpan: rows }` (full grid).
  - 3-pass 0-based occupancy packer: fully pinned (`col` + `row`) -> partially pinned (`col` or `row`) -> unpinned, scanning in `flow` order.
  - Hairlines are single-side-owned (`right` / `bottom` neighbor edges only). Unfilled/unthemed modules without explicit `padding` receive neighbor-aware default insets (`dividedInsetX` / `dividedInsetY`) regardless of `dividers`. When `theme` is set without explicit `fill`, `slideGrid` defaults lowered `fill` to `"canvas"` (matching `c.page({ theme })`; `GridModule.fill` stays omitted on `module()`'s returned DTO; explicit `fill` overrides `"canvas"`; unthemed modules omit `fill`; use raw core `box({ theme })` for transparent theme scoping). When a module specifies both (`theme` or `fill`) and an active hairline stroke, an outer `box` owns `label` and `stroke` (resolved under the parent theme) and an inner `box` owns `theme`/`fill`/`padding`.
  - `tag`: Optional eyebrow rendered in `tracker` (allowed without `title`, as is `subtitle`).
  - `footer`: `InlinesInput | NodeSpec` rendered in a top-bordered (`0.5pt solid borderStrong`) box. Inserts `vSpacer(cardFooterMinGap)` (`9pt`) when any of `tag`, `title`, `subtitle`, or `body` is present; independently (including on footer-only modules), inserts `spring(1)` unless `body` already contains a `flex` child.

### Structural Bodies & Micro-Atoms

- `hero({ align?, valign?, eyebrow?, numeral?, title?, titleScale?, rule?, subtitle?, byline?, meta?, note?, label? })`:
  - Unified cover / section-divider / closing body; requires at least one content field (`eyebrow`, `numeral`, `title`, `subtitle`, `byline`, `meta`, or `note`; `{}` or `{ rule: "accent" }` alone throws `INVALID_VALUE`).
  - Defaults: `align: "start"` (`"start" | "center"`; `"end"` throws `INVALID_VALUE`), `valign: "optical"` (`0.85` / `1.15` vertical springs; alternatives `"top"` [adds `profile.insets.heroTop` top padding: `36pt` in `16:9`, `48pt` in `4:5`] | `"center"`), `titleScale: "display"` (`"display" | "section"`), `rule: "none"` (`"accent" | "none"`; `"accent"` draws a `48x2.5pt` bar filled with `"secondary"`, not `"accent"`).
  - `byline`: `{ author?: string | readonly string[], date?: string }` (at least one required; `author: []` rejected).
  - `meta`: Non-empty `readonly { label: string, value: InlinesInput }[]` (uncapped length; does **not** strip `Maybe` entries; `"row"` of `auto` slots with `36pt` gap on `16:9` — can overflow `maxWidths.hero` `720pt` — and `"stack"` on `4:5`).
- `toc(entries)` / `toc({ columns?, cols?, colGap?, label? }, entries)`:
  - `entries`: Non-empty `readonly Maybe<{ number?, title: InlinesInput, target: string }>[]`. Omitted `number` defaults to 1-based zero-padded 2-digit index (`"01"`, `"02"`, ...) assigned globally before multi-column slicing. `target` is a `Page.id` (forbids `#` anywhere and whitespace -> `INVALID_VALUE`, control chars -> `CONTROL_CHARACTER`; no nested links inside `title`). Wraps **both** `title` and `pageRef(target)` in clickable `#target` links (`number` is unlinked).
  - `columns` defaults: `{ number: "NO.", section: "SECTION", page: "PAGE" }` (repeated per column with fresh header `box` instances).
  - `cols`: Optional safe integer `>= 1` (default `1`, `INVALID_VALUE` at `"cols"`). Clamped to `effectiveCols = Math.min(cols, entries.length)`; `effectiveCols === 1` emits verbatim single-column `box -> stack`, while `effectiveCols >= 2` partitions entries in balanced column-first order (`floor(n/k) + (i < n%k ? 1 : 0)`, each column carrying its `1.5pt primary` header rule and `1.2pt primary` closing rule) inside `row({ gap: colGap, valign: "start" }, ...)`. `colGap`: optional finite number `>= 0` (default `profile.gaps.tocColumns`: `18pt`), eagerly validated even when `cols === 1` or clamped (`INVALID_VALUE` at `"colGap"`).
- `exhibitFrame({ tag?, title?, subtitle?, body, bodySize?, source?, fill?, stroke?, padding?, radius?, theme?, label? })`:
  - Delegates to core `exhibit()` with format `exhibitHeader` / `exhibitBody` gaps and default `bodySize: { type: "flex", weight: 1 }`. `source` takes `InlinesInput` directly and does **not** prepend a `"Source:"` label (unlike `footer({ source: source(...) })`). When `theme` is set without explicit `fill`, defaults `fill` to `"canvas"` (matching `c.page({ theme })`; explicit `fill` overrides `"canvas"`; unthemed frames omit `fill`; use raw core `exhibit({ theme })` for transparent theme scoping). When any framing prop (`fill`, `stroke`, `padding`, `radius`, `theme`) is passed, sets both `align: "stretch"` and `valign: "stretch"` on the wrapper box.
- `p(runs, { align?, color?, label? }?)` — body paragraph (allows empty `runs`, unlike `takeaway`, `disclaimer`, `source`, headings, and `kpi`).
- `bullets(items, { marker?, start?, suffix?, indent?, subIndent?, itemGap?, markerColor?, color?, label? }?)`:
  - `marker`: `"square"` (default) | `"disc"` | `"dash"` | `"number"`. `start` / `suffix` are rejected unless `marker === "number"`. `markerColor` defaults to `"muted"`; `itemGap` defaults to `gaps.listItem` (`7.5`/`6.5pt`).
  - Item forms: `string | InlineSpec | readonly Maybe<InlineInput>[] | { runs, children? } | { lead, body, children? }` (bold non-empty lead-in; `body` property is required — omitting it throws `INVALID_VALUE` — though its content may be empty/whitespace-only; cannot mix `runs` with `lead`/`body`). Empty `items: []` lowers to an empty `list`.
- `kpi({ label, value, delta?, deltaTone?, deltaLayout?, note?, align?, nodeLabel? })`:
  - `nodeLabel` sets the diagnostic `Node.label` (`label` is the metric caption).
  - `deltaTone`: `"primary" | "accent" | "positive" | "negative" | "warning" | "muted"` (omitted inherits `kpiDelta` color `"muted"`).
  - `deltaLayout`: `"inline"` (default; appends `\u00A0` + `span({ textStyle: "kpiDelta" })` with ASCII `" "` (`U+0020`) inside `delta` replaced by `\u00A0`; spaces inside `value` are untouched and can still wrap) | `"below"` (separate `text("kpiDelta", ...)` line).
- `takeaway(runs, { tone?, label? }?)` — `"surface"` fill + `2.5pt` left stroke colored by `tone` (`"primary"` default | `"accent" | "positive" | "negative" | "warning"`).

## 4. Text Helpers & Automatic Transforms

- `upper(value: string): string` — locale-independent `String.prototype.toUpperCase()`.
- `applyFinancialTextRules(value: string): string` — idempotent non-breaking insertion:
  - `\u2060` around `/` before case-sensitive `sh` or `SH` with trailing word boundary `\b` (after `($`, `$`, digit, or start of string `^`; e.g. `$42/share` untouched).
  - `\u2060` between ASCII `+`/`-` and `$` before a digit.
  - `\u00A0` replacing a single ASCII space between uppercase `FY`/`CY`/`Q1`–`Q4` and a 4-digit year (`19xx`/`20xx`, optional single ASCII letter `[A-Za-z]?`, bounded by `\b`).
- `applyFinancialInlines(input: InlinesInput): readonly InlineSpec[]` — cycle-guarded traversal applying `applyFinancialTextRules` only to text runs (never alters `link.href` or `pageRef.targetId`; strips `Maybe` entries).

Automatic builder transforms (unlike core `"f10"`, which is verbatim):

- **`upper()` then `applyFinancialTextRules()`** (`"fy 2026"` -> `"FY\u00A02026"`): `branding.subtitle`, `tracker`, `sticker` (recursively on text content runs only; leaves `link.href`, `pageNumber`, `totalPages`, `pageRef.targetId`, and `span.style` untouched), `page.eyebrow`, `module.tag`, `hero.eyebrow`, `hero.meta[].label`, `toc.columns.{number,section,page}`, `exhibitFrame.tag`.
- **`applyFinancialTextRules()` / `applyFinancialInlines()` only**: `branding.title`, `source` (`noteLabel`/`sourceLabel`/`note`/`cite`), `disclaimer`, `page.{title,lead}`, `module.{title,subtitle}` & inline `footer`, `hero.{title,subtitle,byline,meta[].value,note}`, `toc.entries[].title`, `exhibitFrame.{title,subtitle,source}`, `p`, `bullets` (all item forms & nested `children`), `kpi.{label,value,delta,note}` (`kpi.delta` additionally replaces ASCII `" "` with `\u00A0` under `deltaLayout: "inline"`), `takeaway`.
- **Verbatim (no transform)**: `hero.numeral`, `toc.entries[].number`, `bullets` `suffix`, `page.{pageNumber,bookmark}`, `document.metadata`, raw `PageEntrySpec` entries in `document({ pages })`, and any raw `NodeSpec` passed into `page`, `module`, or `exhibitFrame`.

## 5. Theme Token Catalogs

Fonts in all 4 canonical themes: `{ sans: ["Instrument Sans"], serif: ["Newsreader 16pt"], mono: ["IBM Plex Mono"] }`. Light and dark themes within each format are structurally identical outside `colors`. Because `Newsreader 16pt` ships only weights `400`/`700`, overriding styles with `strongWeight: 500` (`body`, `lead`, `heroByline`, `tableRegular`, `tableSchedule`) to `serif` requires `strongWeight: 700` (or `null` via `extendTheme()`) for `strong()` to render bold. With `--no-bundled-fonts` or custom `FontSet`s, Pass 2 validates every role eagerly — also register `Newsreader 16pt` or override `fonts.serif` via `extendTheme()`.

### Color Tokens (`26`)

| Token       | Light     | Dark      | Token          | Light     | Dark      |
| :---------- | :-------- | :-------- | :------------- | :-------- | :-------- |
| `canvas`    | `#FFFFFF` | `#171717` | `benchmark`    | `#737373` | `#A1A1A1` |
| `surface`   | `#F5F5F5` | `#262626` | `actual`       | `#00356B` | `#4B88C9` |
| `cardFill`  | `#FAFAFA` | `#1F1F1F` | `forecast`     | `#1F7A70` | `#3FB6A8` |
| `ink`       | `#171717` | `#FAFAFA` | `series1`      | `#00356B` | `#4B88C9` |
| `body`      | `#262626` | `#E5E5E5` | `series2`      | `#2984D1` | `#95C7F5` |
| `lead`      | `#404040` | `#D4D4D4` | `series3`      | `#9DC3E6` | `#D2E6FA` |
| `muted`     | `#737373` | `#A1A1A1` | `series4`      | `#1F7A70` | `#3FB6A8` |
| `primary`   | `#00356B` | `#6BA8E5` | `series5`      | `#A1A1A1` | `#737373` |
| `secondary` | `#0F4D92` | `#7CB7EE` | `brandRule`    | `#737373` | `#737373` |
| `accent`    | `#C0392B` | `#E06C60` | `borderStrong` | `#D4D4D4` | `#525252` |
| `positive`  | `#17786C` | `#3FB6A8` | `borderLight`  | `#E5E5E5` | `#404040` |
| `negative`  | `#C0392B` | `#E06C60` | `forecastZone` | `#F5F5F5` | `#262626` |
| `warning`   | `#C46A1B` | `#E59A4B` | `legendFill`   | `#FFFFFF` | `#1F1F1F` |

### Text Styles (`40`; `size/leading` in `pt`, `fontRole: "sans"` except `mono`)

| Style                   |   `16:9`    |    `4:5`    | Weight | Color          | Flags                                                    |
| :---------------------- | :---------: | :---------: | :----: | :------------- | :------------------------------------------------------- |
| `brandTitle`            |   `12/14`   |   `13/15`   | `600`  | `primary`      | `letterSpacing: -0.1`                                    |
| `tracker`               |   `9/11`    |   `10/12`   | `500`  | `muted`        | `letterSpacing: 0.6`                                     |
| `slideTitle`            |   `20/22`   | `28/30.75`  | `500`  | `ink`          | `letterSpacing: -0.2`, `strongWeight: 600`               |
| `lead`                  |  `11/15.5`  |   `16/21`   | `400`  | `lead`         | `tnum`, `strong: 500/ink`, `link: secondary (no ul)`     |
| `moduleTitle`           |   `12/16`   |  `18/24.5`  | `500`  | `primary`      | `strongWeight: 600`                                      |
| `subtitle`              |   `9/14`    |   `13/21`   | `400`  | `muted`        | —                                                        |
| `body`                  | `10/14.75`  |  `18/24.5`  | `400`  | `body`         | `tnum`, `strongWeight: 500`, `link: secondary (no ul)`   |
| `mono`                  |  `9/13.5`   |   `12/17`   | `400`  | `body`         | `fontRole: "mono"`, `tnum`                               |
| `source`                |   `8/9.5`   | `10/11.75`  | `400`  | `muted`        | `tnum`, `strong: 600/body`, `link: secondary (no ul)`    |
| `pageNumber`            | `8.5/10.5`  |   `10/12`   | `600`  | `lead`         | `tnum`                                                   |
| `cardFooter`            |  `8/10.25`  | `12/15.25`  | `400`  | `muted`        | `tnum`, `strong: 600/primary`, `link: secondary (no ul)` |
| `kpiLabel`              |   `9/12`    |   `13/17`   | `500`  | `muted`        | —                                                        |
| `kpiValue`              |   `16/19`   |   `32/36`   | `600`  | `primary`      | `tnum`                                                   |
| `kpiDelta`              |   `9/12`    |   `13/17`   | `600`  | `muted`        | `tnum`                                                   |
| `kpiNote`               |  `8/11.5`   |   `13/17`   | `400`  | `muted`        | `tnum`                                                   |
| `takeaway`              | `10/14.25`  |   `18/24`   | `400`  | `ink`          | `tnum`, `strong: 600/primary`, `link: secondary (no ul)` |
| `tocHeader`             |   `8/10`    |   `10/12`   | `500`  | `muted`        | `letterSpacing: 0.6`                                     |
| `tocNum`                |   `9/12`    |   `13/16`   | `500`  | `secondary`    | `tnum`                                                   |
| `tocBody`               |   `10/14`   |   `15/19`   | `500`  | `ink`          | `link: ink (no ul)`                                      |
| `tocPage`               |   `8/12`    |   `12/16`   | `500`  | `primary`      | `tnum`, `link: primary (no ul)`                          |
| `heroEyebrow`           |   `10/12`   |  `11/13.5`  | `600`  | `secondary`    | `letterSpacing: 1`                                       |
| `heroNumeral`           |   `78/64`   |   `78/64`   | `500`  | `borderStrong` | `tnum`                                                   |
| `heroTitleDisplay`      |   `36/38`   |   `36/39`   | `500`  | `ink`          | `letterSpacing: -0.4`, `strongWeight: 600`               |
| `heroTitleSection`      | `28/30.25`  |   `32/35`   | `500`  | `primary`      | `letterSpacing: -0.3`, `strongWeight: 600`               |
| `heroSubtitle`          |   `13/19`   |   `16/22`   | `400`  | `lead`         | `strongWeight: 600`                                      |
| `heroByline`            | `10/12.75`  | `12/15.75`  | `400`  | `muted`        | `strong: 500/body`                                       |
| `heroMetaLabel`         |  `7.5/9.5`  |  `9/11.5`   | `600`  | `muted`        | `letterSpacing: 0.6`                                     |
| `heroMetaValue`         |  `10.5/13`  |  `13/16.5`  | `500`  | `ink`          | `tnum`, `link: secondary (no ul)`                        |
| `heroNote`              | `8.5/10.75` | `10.5/13.5` | `400`  | `muted`        | `tnum`, `strong: 600/body`, `link: secondary (no ul)`    |
| `disclaimer`            |   `8/9.5`   | `8.5/10.25` | `400`  | `muted`        | `strongWeight: 600`, `link: secondary (no ul)`           |
| `tableRegular`          | `10/14.25`  |  `13/17.5`  | `400`  | `ink`          | `tnum`, `strongWeight: 500`                              |
| `tableRegularHeader`    | `10/14.25`  |  `13/17.5`  | `600`  | `primary`      | `tnum`                                                   |
| `tableRegularSection`   | `10/14.25`  |  `13/17.5`  | `600`  | `primary`      | `tnum`                                                   |
| `tableRegularSubtotal`  | `10/14.25`  |  `13/17.5`  | `600`  | `ink`          | `tnum`                                                   |
| `tableRegularTotal`     | `10/14.25`  |  `13/17.5`  | `700`  | `ink`          | `tnum`                                                   |
| `tableSchedule`         |  `9/11.5`   |   `11/14`   | `400`  | `ink`          | `tnum`, `strongWeight: 500`                              |
| `tableScheduleHeader`   |  `9/11.5`   |   `11/14`   | `600`  | `primary`      | `tnum`                                                   |
| `tableScheduleSection`  |  `9/11.5`   |   `11/14`   | `600`  | `primary`      | `tnum`                                                   |
| `tableScheduleSubtotal` |  `9/11.5`   |   `11/14`   | `600`  | `ink`          | `tnum`                                                   |
| `tableScheduleTotal`    |  `9/11.5`   |   `11/14`   | `700`  | `ink`          | `tnum`                                                   |

### Table Styles (`2`: `regular`, `schedule`) & Chart Theme

- Both `regular` and `schedule` set `valign: "center"`, `headerFill` and `stripeFill` to `{ type: "solid", color: "surface" }`, `topRule`/`bottomRule`: `1pt solid primary`, `headerBottom`/`subtotalTop`/`totalTop`: `0.45pt solid borderStrong`, `headerRowRule`/`rowRule`/`sectionBottom`: `0.45pt solid borderLight` (stored in canonical JSON as `{ type: "solid", weight, color }`), and their matching 5 per-kind text styles (`tableRegular*` / `tableSchedule*`).
- `cellPadding`: `regular` = `7.5pt` all sides (`16:9` & `4:5`); `schedule` = `4.5pt` (`16:9`) / `5pt` (`4:5`).
- `chart`: `fontRole: "sans"`, `series: ["series1".."series5"]`, `actualColor: "actual"`, `forecastColor: "forecast"`, `positiveColor: "positive"`, `negativeColor: "negative"`, `mutedBarColor: "series5"`, `axisColor: "borderStrong"`, `gridColor: "borderLight"`, `labelColor: "body"`, `mutedLabelColor: "muted"`, `forecastZoneFill: "forecastZone"`, `legendCardFill: "legendFill"`, `legendCardBorder: "borderLight"`, `calloutFill: "cardFill"`, `referenceLineColor: "accent"`, `markerHaloColor: "canvas"`, `minPlotSize: 80x50pt`.
  - `16:9`: `compactThresholds: 300x190pt`; `regular` `tick 8.2 / axis 8.5 / value 7.6 / legend 8`; `compact` `7.2 / 7.8 / 6.8 / 7.2`.
  - `4:5`: `compactThresholds: 260x180pt`; `regular` `tick 10.5 / axis 11.5 / value 10 / legend 10.5`; `compact` `9.5 / 10.5 / 9 / 9.5`.
