# Themes, Assets, and Runtime Reference

Inspect full theme, asset, runtime, and validation types in `node_modules/f10-engine/dist/{spec,theme,built,runtime,validate}.d.ts` and `dist/node/index.d.ts`.

## 1. `ThemeSpec` & Color Rules

Every entry in `DocumentSpec.themes` is a complete `ThemeSpec` with no implicit core theme, palette, or font defaults. Map keys across `themes`, `colors`, `fonts`, `textStyles`, and `tableStyles` must be non-blank and control-char-free.

### Theme Fields

- `colors` keys and values: Keys cannot start with `#` (`INVALID_IDENTIFIER`); values must be `#RRGGBB` or `#RRGGBBAA` hex literals, rejecting 3- or 4-digit hex and token aliases with `INVALID_COLOR`.
- Color resolution outside `colors`: Leading `#` parses as literal hex, and any other non-blank string resolves as an active theme token (`UNKNOWN_COLOR_TOKEN` if absent); theme-internal refs validate eagerly in Pass 1.
- `fonts`: Ordered fallback stacks per role where `[]` throws `INVALID_VALUE`; Pass 2 validates every family across all `DocumentSpec.themes` against `FontSet` via Unicode lowercase matching (`UNKNOWN_FONT_FAMILY`).
- `textStyles` required fields: Each entry requires `fontRole`, `size > 0`, `weight` (`u16` `1..=1000`), `leading > 0`, and `color`.
- `textStyles` defaults: Optional fields default to `italic: false`, `letterSpacing: 0` (negative `f32` allowed), `strongWeight` fallback `max(current, 700)`, `linkUnderline: false`, and `tnum: false`.
- `tableStyles`: Required on `ThemeSpec` (`theme()` defaults omitted `tableStyles` to `{}`); each entry requires `cellPadding >= 0` and `textStyle`.
- `tableStyles` fallbacks: Optional `headerPadding` falls back to `cellPadding`, `valign` defaults to `"start"`, and per-kind `valign` and `textStyle` fall back to the base style.
- `chart?` validation: Validated eagerly in Pass 1 whenever present and required for any `chart` under that theme (`MISSING_CHART_THEME`).
- `chart?` structure: `series` requires `length >= 1`, every `*Fill` field (`forecastZoneFill`, `legendCardFill`, `calloutFill`) is a color ref `string` rather than a `FillSpec`, and all `compactThresholds`, `minPlotSize`, and `typography` dimensions must be `> 0`.
- `chart.lineWidths`: Optional `{ regular, compact }` object with `primary`, `secondary`, and `muted` `> 0` defaults to `2.0`, `1.4`, and `0.95pt` regular and `1.6`, `1.15`, and `0.8pt` compact.
- Line-width swatch clamping: Plotted lines follow `regular` or `compact`, series legend swatches always use `lineWidths.regular` clamped at `3.0pt`, and fixed-width mark swatches ignore `lineWidths`.

### Lexical Theme Scoping & Theme Helpers

- Lexical scoping: `box.theme` overrides `PageSpec.theme`, which overrides `DocumentSpec.defaultTheme` (bidirectional; unknown theme throws `UNKNOWN_THEME`).
- Activation timing: `PageSpec.theme` activates before `page.fill`; `box.theme` activates before `box.fill` and `box.stroke`.
- `theme()`: Lowers `EdgesInput` and `FillInput` shorthands in `tableStyles`, enforces strict own keys and finite `f32` numbers (`INVALID_VALUE`), and rejects `extends`, which is valid only in `extendTheme()`.
- `document()` `themes[*]`: Validates canonical `ThemeSpec` inputs without lowering shorthands (see Section 5 for raw-spec unknown-key passthrough).
- `appendFallbackFonts()`: Appends family names to existing roles with case-sensitive deduplication while preserving `chart`, throwing `INVALID_VALUE` on non-array stacks and `UNKNOWN_FONT_ROLE` on unlisted roles.

#### `extendTheme()`

Returns an immutable deep-cloned `ThemeSpec`:

- `colors` and `fonts`: `colors` merges per key, `fonts` replaces each patched role stack wholesale, and map entries cannot be deleted via `null`.
- `textStyles` and `tableStyles`: Existing entries shallow-merge (patching an optional property to `null` removes it; patching a required property to `null` throws `INVALID_VALUE`), and new entries without `extends` require all required fields.
- Style `extends`: Rebases onto the named style in the post-patch registry regardless of key order, deep-clones inherited objects, and omits `extends` from output (`INVALID_VALUE` on non-string, blank, or cycle; `UNKNOWN_TEXT_STYLE` or `UNKNOWN_TABLE_STYLE` if missing).
- `chart` merging: Deep-merges nested sizing, typography, and `lineWidths` objects (`series` replaces wholesale), and clears `chart` or `chart.lineWidths` when set to `null`.
- Introducing `chart` or `lineWidths`: Adding `chart` to a chartless base requires all required fields (`lineWidths` stays optional); introducing `lineWidths` onto a base without it requires all 6 `regular` and `compact` `primary`, `secondary`, and `muted` fields.

## 2. Bundled Fonts & Hermetic `FontSet`

Default WASM builds bundle 3 Latin variable families (6 `.ttf` faces, Roman and Italic, `~1,682 KiB`):

| Family            | Variable axes & defaults                                                 | Notable coverage                                                                                                                                         | Notable omissions                                                                                                                 |
| :---------------- | :----------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------- |
| `Instrument Sans` | `wdth` `75..=100` (`100`), `wght` `400..=700` (`400`)                    | Arrows (`← ↑ → ↓ ↔ ↕ ↖ ↗ ↘ ↙`), `×`, `÷`, `−` (`U+2212`), `‰`, `°`, `§`, `¶`, `€`, `£`, `¥`                                                              | `±`, `≤`, `≥`, `≈`, `≠`, `†`, `‡`, `¼`, `½`, `¾`, superscripts `⁰`, `¹`, `²`, `³`, `′`, `″`, Greek (`Δ`), `∞`, `▲`, `▼`, `●`, `■` |
| `JetBrains Mono`  | `wght` `100..=800` (`400`), default-on `calt` ligatures, `0.600em` width | Arrows (`U+2190..U+2199`), `±`, `≤`, `≥`, `≈`, `≠`, `†`, `‡`, `¼`, `½`, `¾`, Greek (`Δ` `U+0394`, `α`, `β`, `σ`), `∞`, `√`, `∑`, `∏`, `▲`, `▼`, `●`, `■` | `₹`; plus cross-family gaps below                                                                                                 |
| `Newsreader`      | `wght` `200..=800` (`400`), `opsz` `6..=72` (`18`, auto-bound to size)   | `±`, `≤`, `≥`, `≈`, `≠`, `†`, `‡`, `¼`, `½`, `¾`, `⁰`, `¹`, `²`, `³`, `′`, `″`, `₹`, `×`, `÷`, `−`, `‰`                                                  | Arrows, Greek (`Δ`), `∞`, geometric markers (`▲`, `▼`, `●`, `■`)                                                                  |

- Cross-family gaps: Append sibling bundled families via `appendFallbackFonts()` to cover single-family gaps without external files.
- Symbols absent from all 3 families: `‱`, `∆` (`U+2206`, distinct from Greek `Δ` `U+0394`), `✓`, `✗`, `★`, `☆`, `≪`, and `≫` require an external fallback font.
- Supported font formats: Accepts static and variable TrueType (`glyf`, `gvar`) and static `CFF` or variable `CFF2` OpenType in `.ttf`, `.otf`, `.ttc`, and `.otc`; core runs and embedded SVGs resolve `wght`, `wdth`, `ital`, `slnt`, and automatic `opsz`.
- `FontSet` construction: `new FontSet()` starts empty; `FontSet.withBundledLatin()` loads the 6 bundled faces (`INVALID_FONT` on fontless builds).
- `FontSet.register()`: Registers bytes atomically, rejects malformed `fvar` tables (`EMPTY_FONT_DATA`, `INVALID_FONT`, `INVALID_VALUE`, `FONT_REGISTRY_CAPACITY_EXCEEDED`), and returns `FontFaceInfo[]`.
- Compile-time snapshot: `CompiledDocument` snapshots `FontSet` at compile time, so later mutation or disposal never affects emission.

## 3. Binary Assets, `FontSource` & `BuiltDocument`

### Supported Image Formats (Magic-Byte Sniffed)

- Raster formats: Accepts `PNG`, `JPEG` (strict marker framing; EXIF `1..=8` swaps natural axes on `5..=8`, malformed or absent EXIF defaults to normal), and `WebP`.
- Raster rejections (`INVALID_IMAGE_ASSET`): Rejects `GIF`, empty bytes, zero dimensions, unrecognized bytes, and decoded rasters `> 256 MiB`.
- Deduplication: Referenced assets decode and embed once in AST pre-order (`UNKNOWN_IMAGE_ASSET` if missing); unused keys in `ImageAssets` or `assetBytes` are ignored even if corrupt.
- Eager `BuiltDocument` hydration: `compile()` eagerly validates and hydrates every entry in `BuiltDocument.assets` and `BuiltDocument.fonts`, so unused missing files or corrupt fonts fail upfront.

#### Vector (`SVG` & `SVGZ`, query `hasSvgSupport()`)

- Hermetic fonts: Parses against `FontSet` with zero OS fonts; CSS generic families `sans-serif`, `serif`, and `monospace` are unmapped.
- Explicit `font-family`: Set a single explicit `font-family` per `<text>` or `<tspan>` when mixing scripts, symbols, or `.ttc` faces, because SVG fallback ignores secondary list families and scans registered faces in load order.
- Embedded images: Ignores external or filesystem `<image href>` values; embedded `data:` URIs allow `image/png`, `image/jpeg`, `image/jpg`, `image/webp`, `image/svg+xml`, and magic-byte-sniffed `text/plain` (validated in Pass 2).
- Pass 2 bounds (`INVALID_IMAGE_ASSET`): Rejects applied `<filter>` elements, coordinates outside `-1e9..=1e9`, and extents outside `1e-6..=1e9`.
- Pass 4 placement errors: Rejects out-of-range PDF placement coordinates or scales with `PDF_EMIT_FAILED` and non-positive SVG sizes or non-finite raster transforms with `RASTER_EMIT_FAILED`.

### `ImageAssets` & `BuiltDocument` Contracts

- `ImageAssets`: `insert(key, bytes)` stores bytes lazily and overwrites duplicate keys; `CompiledDocument` retains decoded referenced images at compile time.
- `assetBytes()` and `assetFile()`: `assetBytes()` validates a `Uint8Array` for `assets` or `fonts`; `assetFile()` requires an untrimmed non-blank string (Node enforces a regular file in `fonts` with `INVALID_FONT`).
- `fontDir()`: Valid in `fonts` only for a non-blank path, loading top-level `.ttf`, `.otf`, `.ttc`, and `.otc` regular files case-insensitively in non-recursive UTF-16 order (follows symlinks, skips subdirectories, requires `>= 1` font, else `INVALID_FONT`).
- `builtDocument()`: Enforces exact own keys (`{"spec", "assets", "fonts", "bundledLatin"}`), strips `undefined` asset entries, rejects sparse or `undefined` `fonts` elements, and requires `boolean` `bundledLatin`; `isBuiltDocument()` checks for a plain object with a plain-object `spec`.
- Envelope key checks: `compile()` and `hydrateAssetManifest()` enforce exact own keys on `BuiltDocument`, `AssetSource`, and `FontSource`; `checkVideo()` and `renderVideo()` apply the same hydration and conflict checks (`references/video-audio-and-cli.md` Section 3).
- Option conflicts (`INVALID_VALUE`): Combining non-empty `BuiltDocument.assets` with `options.images`, or non-empty `BuiltDocument.fonts` or explicit `bundledLatin !== undefined` with `options.fonts`, throws `INVALID_VALUE`.
- Empty manifest allowances: Empty `assets: {}` or empty `fonts: []` with `bundledLatin: undefined` stay allowed alongside options, and temporary hydrated handles always dispose in `finally`.

## 4. Browser (`"f10-engine"`) vs Node.js (`"f10-engine/node"`) Runtime

- Sync vs async: `init()` is the only async core API; `initSync()`, `initNode()`, probes, formatters, `compile()`, and all `"f10-engine/node"` helpers are synchronous.
- Export conditions: `"f10-engine"` resolves a lazy-init Node wrapper under `"node"` and a browser-safe bundle under `"browser"` and `"default"`.
- Node entrypoint: `"f10-engine/node"` exports 11 host helpers (`initNode`, `compile`, 5 disk loaders, 4 file writers) operating on `"f10-engine"` classes without re-exporting them.

### WASM Initialization

- Browser (`"f10-engine"`): Call `await init(source?)`, which fetches sibling WASM when `source` is omitted, or `initSync(bytes)` before runtime calls.
- Node.js (`>=22.18.0`): Importing `"f10-engine"` loads zero WASM upfront; the first runtime call, no-arg `await init()`, or `initNode()` loads bundled WASM synchronously unless an explicit `init(source)` or `initSync(bytes)` ran first.
- Idempotency and retry: Init is idempotent, concurrent `init()` calls share one promise, and failed init throws `INIT_FAILED` with `cause` while allowing retry.
- Lifecycle errors: `isInitialized()` is side-effect-free; pre-init calls throw `NOT_INITIALIZED`, and calls during in-flight async `init()` throw `INIT_IN_PROGRESS`.

### Compile, Probes, Guards & Node Helpers

- Root probes, formatters, and guards (`"f10-engine"` only; see `dist/index.d.ts`): Exports capability probes such as `hasBundledFonts()`, `hasPptxSupport()`, `hasRasterSupport()`, and `hasSvgSupport()`, number formatters `formatNumber()` and `formatSignedDelta()`, and runtime, error, and diagnostic type guards.
- Root `compile()`: Auto-loads `FontSet.withBundledLatin()` on plain `DocumentSpec` when `options.fonts` omits (`INVALID_FONT` on fontless builds), hydrates `assetBytes` respecting `bundledLatin ?? true`, and rejects disk `assetFile` and `fontDir` with `INVALID_VALUE`.
- Node `compile()` (`"f10-engine/node"`): Also hydrates `assetFile` and `fontDir` relative to `baseDir ?? process.cwd()`.
- Disk font loaders (`"f10-engine/node"`): `loadFontFile()`, `loadFonts()` with default `bundledLatin: true`, and `withFallbackFonts()`, which stages validation before mutating `fontSet`, all reject directories and non-regular files with `INVALID_FONT`.
- Disk image loaders (`"f10-engine/node"`): `loadImageFile()` and `hydrateAssetManifest()`.
- Handle disposal: `FontSet`, `ImageAssets`, and `CompiledDocument` implement `Disposable` (idempotent `dispose()` and `[Symbol.dispose]()`; `.disposed` never throws).
- Deterministic linear-memory free: Using `using` or `.dispose()` calls `raw.free()` on Rust/WASM linear memory deterministically instead of waiting on `FinalizationRegistry` GC; post-disposal calls throw `HANDLE_DISPOSED`, and forged objects throw `TypeError`.

Node file writers (`"f10-engine/node"`): all 4 emit bytes before creating missing parent directories and wrap I/O errors with `cause`:

| Writer           | Write error code     | Option validation                                                                              |
| :--------------- | :------------------- | :--------------------------------------------------------------------------------------------- |
| `savePdf()`      | `PDF_EMIT_FAILED`    | Strict plain object and known own keys in TS (`INVALID_VALUE`)                                 |
| `saveDebugPdf()` | `PDF_EMIT_FAILED`    | Plain object in TS (`INVALID_VALUE`); strips `baseDir`, forwards rest to WASM (`INVALID_JSON`) |
| `savePptx()`     | `PPTX_EMIT_FAILED`   | Plain object in TS (`INVALID_VALUE`); strips `baseDir`, forwards rest to WASM (`INVALID_JSON`) |
| `savePng()`      | `RASTER_EMIT_FAILED` | Plain object in TS (`INVALID_VALUE`); strips `baseDir`, forwards rest to WASM (`INVALID_JSON`) |

Blank-path error split (non-string paths always throw `INVALID_VALUE`):

| Error code            | Entrypoints rejecting blank paths                                                                                                                                                  |
| :-------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `INVALID_VALUE`       | `assetFile(" ")`, `fontDir(" ")`, `baseDir: " "`, and all 4 `save*` `outputPath` args                                                                                              |
| `INVALID_IMAGE_ASSET` | `loadImageFile`, `hydrateAssetManifest`, and Node `compile()` raw image `{ type: "file", path: " " }`                                                                              |
| `INVALID_FONT`        | `loadFontFile`, `loadFonts`, `withFallbackFonts`, and Node `compile()` raw font `{ type: "file", path: " " }` or `{ type: "dir", path: " " }`, or non-regular or empty-dir targets |

## 5. Upfront Boundary Guards & Serialization (`"f10-engine"`)

- Strict builder and option guards: Spec, layout, chart, and theme builders attach `astPath`, while `BuiltDocument`, `compile()`, `savePdf()`, and disk loaders omit it; all reject non-plain objects and unknown keys (even `undefined`) with `F10Error("INVALID_VALUE")`.
- Box stroke exception: `BoxStrokeInput` on `box` throws `INVALID_BOX_STROKE` rather than `INVALID_VALUE` (`references/primitives-and-layout.md` Section 1); for `saveDebugPdf()`, `savePptx()`, and `savePng()` forwarding, see Section 4.
- `CompiledDocument` options: Emit and markdown methods enforce finite numbers in TS (`INVALID_VALUE`) and serialize via `JSON.stringify` to WASM without an upfront plain-object guard.
- `CompiledDocument` JSON option behavior: Unknown keys, circular or `BigInt` values, and JSON type mismatches throw `INVALID_JSON`, while objects serializing to `{}` such as `Map`, `Set`, `RegExp`, or empty class instances decode as default options.
- Raw-spec passthrough: `assertFiniteDocumentSpec()`, `serializeDocumentSpec()`, `document()` `themes[*]`, and raw JSON `compile()` preserve unknown own keys for Rust Pass 1 `deny_unknown_fields` (`INVALID_JSON`), while cyclic references fail upfront with `INVALID_VALUE`.
- Numeric normalizers: `normalizeFiniteNumber()` enforces finite `f32` and `normalizeFiniteF64()` enforces finite `f64`; both normalize `-0 -> 0`.
- `assertFiniteDocumentSpec()`: Deep-clones with `-0 -> 0`, drops `undefined` object keys, and enforces `f64` on chart data, limits, and marks and `f32` elsewhere.
- `assertFiniteDocumentSpec()` rejections (`INVALID_VALUE`): Rejects cycles, non-plain objects, sparse holes, `undefined` array elements, `toJSON` hooks, `bigint`, `function`, and `symbol`.
- `serializeDocumentSpec()` and `formatMapKey()`: `serializeDocumentSpec()` runs the same finiteness checks read-only before `JSON.stringify` inside `compile()`; `formatMapKey()` formats escaped AST map segments (e.g., `themes["light"]`).
