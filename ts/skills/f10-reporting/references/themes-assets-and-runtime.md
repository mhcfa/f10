# Themes, Assets, and Runtime Reference

Theme registries, lexical switching, bundled fonts, `BuiltDocument` manifests, image decoding, browser vs Node.js WASM runtimes, and upfront TS boundary guards. Inspect full class and interface declarations in `node_modules/f10-engine/dist/{spec,theme,built,runtime,validate}.d.ts` and `dist/node/index.d.ts`.

## 1. `ThemeSpec` & Color Rules

Every entry in `DocumentSpec.themes` is a complete `ThemeSpec` with no implicit core theme, palette, or font defaults. Map keys across `themes`, `colors`, `fonts`, `textStyles`, and `tableStyles` must be non-blank and control-char-free:

- **`colors`:**
  - Keys cannot start with `#` (`INVALID_IDENTIFIER`); values must be `#RRGGBB` or `#RRGGBBAA` hex literals (3/4-digit hex and token aliases fail with `INVALID_COLOR`).
  - Outside `ThemeSpec.colors`, leading `#` parses as literal hex and any other non-blank string resolves as a token in the active theme (`UNKNOWN_COLOR_TOKEN` if absent). Theme-internal refs validate eagerly in Pass 1.
- **`fonts`:** Ordered fallback stacks per role (`[]` fails with `INVALID_VALUE`). Pass 2 validates every family across all `DocumentSpec.themes` against `FontSet` via Unicode lowercase matching (`UNKNOWN_FONT_FAMILY`).
- **`textStyles`:** Require `fontRole`, `size > 0`, `weight` (`u16` `1..=1000`), `leading > 0`, and `color`. Optional fields default to `italic: false`, `letterSpacing: 0` (negative `f32` allowed), `strongWeight` fallback `max(current, 700)`, `linkUnderline: false`, and `tnum: false`.
- **`tableStyles`:** Required on `ThemeSpec` (`theme()` defaults omitted `tableStyles` to `{}`). Each entry requires `cellPadding >= 0` and `textStyle`; optional `headerPadding` falls back to `cellPadding`, `valign` defaults `"start"`, and per-kind `valign`/`textStyle` fields fall back to `valign`/`textStyle`.
- **`chart?`:**
  - Validated eagerly in Pass 1 whenever present and required for any `chart` under that theme (`MISSING_CHART_THEME`).
  - `series` requires `length >= 1`, every `*Fill` property (`forecastZoneFill`, `legendCardFill`, `calloutFill`) is a color ref `string` (not a `FillSpec`), and all `compactThresholds`/`minPlotSize`/`typography.{regular,compact}` dimensions must be `> 0`.
  - Optional `lineWidths` (`{ regular, compact }` with `primary`/`secondary`/`muted` `> 0`, defaulting to `2.0 / 1.4 / 0.95pt` regular and `1.6 / 1.15 / 0.8pt` compact) configures plotted series line widths (`regular` vs `compact`) and series legend swatches (always using `lineWidths.regular`, clamped at `3.0pt`; fixed-width mark swatches ignore `lineWidths`).

### Lexical Theme Scoping & Theme Helpers

- **Scoping:** `box.theme` overrides `PageSpec.theme`, which overrides `DocumentSpec.defaultTheme` (bidirectional; unknown theme throws `UNKNOWN_THEME`). `PageSpec.theme` activates before `page.fill`; `box.theme` activates before `box.fill` and `box.stroke`.
- **`theme(input)`:** Lowers `EdgesInput`/`FillInput` shorthands in `tableStyles`, enforces strict allowed own keys and finite `f32` numbers (`INVALID_VALUE`), and rejects `extends` (valid only in `extendTheme()` patches).
- **`document()` `themes[*]`:** Validates canonical `ThemeSpec` inputs without lowering shorthands (see Section 5 for raw-spec unknown-key passthrough).
- **`extendTheme(base, patch)`:** Returns an immutable deep-cloned `ThemeSpec`:
  - `colors` merges per key; `fonts` replaces each patched role stack wholesale; map entries cannot be deleted via `null`.
  - Existing `textStyles`/`tableStyles` shallow-merge (patching an optional property to `null` removes it; patching a required property to `null` throws `INVALID_VALUE`). New entries without `extends` require all required fields.
  - `extends?: string` on a style patch rebases onto the named style in the post-patch registry regardless of key order, deep-clones inherited objects, and omits `extends` from output (`INVALID_VALUE` on non-string/blank/cycle; `UNKNOWN_TEXT_STYLE` / `UNKNOWN_TABLE_STYLE` if missing).
  - `chart` deep-merges nested sizing, typography, and `lineWidths` objects (`series` replaces wholesale), and clears `chart` or `chart.lineWidths` when `null`.
  - Adding `chart` to a chartless base requires all required fields (`lineWidths` remains optional); introducing `lineWidths` onto a base without it requires all 6 `lineWidths.{regular,compact}.{primary,secondary,muted}` fields.
- **`appendFallbackFonts(base, fallbacks)`:** Appends family names to existing roles with case-sensitive deduplication while preserving `chart`. Rejects non-array stacks (`INVALID_VALUE`) and unlisted roles (`UNKNOWN_FONT_ROLE`).

## 2. Bundled Fonts & Hermetic `FontSet`

Default WASM builds bundle 3 Latin variable families (6 `.ttf` faces, Roman + Italic, `~1,682 KiB`):

- **`Instrument Sans`** (`wdth` `75..=100` default `100`, `wght` `400..=700` default `400`): Covers arrows (`← ↑ → ↓ ↔ ↕ ↖ ↗ ↘ ↙`), `×`, `÷`, `−` (`U+2212`), `‰`, `°`, `§`, `¶`, `€`/`£`/`¥`; omits `±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`, superscripts `⁰`/`¹`/`²`/`³`, `′`/`″`, Greek (`Δ`), `∞`, and geometric markers (`▲`/`▼`/`●`/`■`).
- **`JetBrains Mono`** (`wght` `100..=800` default `400`, default-on `calt` ligatures, `0.600em` advances): Covers arrows (`U+2190..U+2199`), `±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`, Greek (`Δ` `U+0394`, `α`, `β`, `σ`), `∞`, `√`, `∑`, `∏`, and geometric markers (`▲`/`▼`/`●`/`■`).
- **`Newsreader`** (`wght` `200..=800` default `400`, `opsz` `6..=72` default `18`, auto-bound to effective font size): Covers `±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`, `⁰`/`¹`/`²`/`³`, `′`/`″`, `₹`, `×`, `÷`, `−`, `‰`; omits arrows, Greek (`Δ`), `∞`, and geometric markers.
- **Cross-family gaps:** Append sibling bundled families via `appendFallbackFonts()` to fill single-family gaps without external files. Symbols absent from all 3 families (`‱`, `∆` `U+2206` vs Greek `Δ` `U+0394`, `✓`/`✗`, `★`/`☆`, `≪`/`≫`) require an external fallback font.
- **Supported font formats & `FontSet`:** Supports static and variable TrueType (`glyf`/`gvar`) and OpenType (static `CFF` and variable `CFF2`) in `.ttf`/`.otf`/`.ttc`/`.otc`. Core runs and embedded SVGs resolve `wght`/`wdth`/`ital`/`slnt` plus automatic `opsz`.
- **`FontSet` lifecycle:**
  - `new FontSet()` starts empty; `FontSet.withBundledLatin()` loads the 6 bundled faces (`INVALID_FONT` on fontless builds).
  - `register(bytes)` is atomic, rejects malformed `fvar` tables (`EMPTY_FONT_DATA`, `INVALID_FONT`, `INVALID_VALUE`, `FONT_REGISTRY_CAPACITY_EXCEEDED`), and returns registered `FontFaceInfo[]`.
  - `CompiledDocument` snapshots `FontSet` at compile time, so later mutation or disposal never affects emission.

## 3. Binary Assets, `FontSource` & `BuiltDocument`

### Supported Image Formats (Magic-Byte Sniffed)

- **Raster:** `PNG`, `JPEG` (strict marker framing; EXIF `1..=8` swaps natural axes on `5..=8`, malformed/absent EXIF defaults to normal), and `WebP`. `GIF`, empty bytes, zero dimensions, unrecognized bytes, and decoded rasters `> 256 MiB` fail with `INVALID_IMAGE_ASSET`.
- **Vector (`SVG` / `SVGZ`, query `hasSvgSupport()`):**
  - Parsed hermetically against `FontSet` (zero OS fonts; CSS generic families `sans-serif`/`serif`/`monospace` are unmapped).
  - Set a single explicit `font-family` per `<text>`/`<tspan>` when mixing scripts, symbols, or `.ttc` faces, because SVG fallback ignores secondary families in `font-family` stacks and scans registered faces in load order.
  - External/filesystem `<image href>` values are ignored; embedded `data:` URIs allow `image/png`, `image/jpeg`, `image/jpg`, `image/webp`, `image/svg+xml`, and magic-byte-sniffed `text/plain` (validated in Pass 2).
  - Pass 2 rejects applied `<filter>` elements, coordinates outside `-1e9..=1e9`, and extents outside `1e-6..=1e9` (`INVALID_IMAGE_ASSET`).
  - Pass 4 rejects out-of-range PDF placement coordinates or scales (`PDF_EMIT_FAILED`) and non-positive SVG sizes or non-finite raster placement transforms (`RASTER_EMIT_FAILED`).
- **Deduplication & eager checks:** Referenced assets decode and embed once in AST pre-order (`UNKNOWN_IMAGE_ASSET` if missing); unused keys in `ImageAssets` or `assetBytes` are ignored even if corrupt. Conversely, `compile()` eagerly validates and hydrates every entry in `BuiltDocument.assets` and `BuiltDocument.fonts`, so unused missing files or corrupt `BuiltDocument.fonts` fail upfront.

### `ImageAssets` & `BuiltDocument` Contracts

- **`ImageAssets`:** `insert(key, bytes)` stores bytes lazily and overwrites duplicate keys; `CompiledDocument` retains decoded referenced images at compile time.
- **Source helpers:**
  - `assetBytes(bytes)` validates a `Uint8Array` (usable in `assets` and `fonts`).
  - `assetFile(path)` requires a non-blank string (untrimmed; usable in `assets` and `fonts`; Node enforces a regular file in `fonts` with `INVALID_FONT`).
  - `fontDir(path)` requires a non-blank string (valid in `fonts` only) and loads top-level `.ttf`/`.otf`/`.ttc`/`.otc` regular files case-insensitively in non-recursive UTF-16 order (following symlinks, skipping subdirectories, requiring `>= 1` font file, else `INVALID_FONT`).
- **`builtDocument({ spec, assets?, fonts?, bundledLatin? })`:** Enforces exact own keys (`{"spec", "assets", "fonts", "bundledLatin"}`), strips `undefined` asset entries, rejects sparse/undefined `fonts` elements, and requires `boolean` for `bundledLatin`. `isBuiltDocument(x)` checks for a plain object with a plain-object `spec`.
- **Envelopes & option conflicts:**
  - `compile()` and `hydrateAssetManifest()` enforce exact own keys on `BuiltDocument`, `AssetSource` (`{"type", "bytes"}` or `{"type", "path"}`), and `FontSource` (`{"type", "bytes"}` for `"bytes"`, `{"type", "path"}` for `"file"`/`"dir"`). `checkVideo()` and `renderVideo()` apply the same hydration and conflict checks (`references/video-audio-and-cli.md` Section 3).
  - Combining non-empty `BuiltDocument.assets` with `options.images`, or combining non-empty `BuiltDocument.fonts` or explicit `bundledLatin !== undefined` with `options.fonts`, throws `INVALID_VALUE` (empty `assets: {}` or empty `fonts: []` with `bundledLatin: undefined` remain allowed). Temporary hydrated handles always dispose in `finally`.

## 4. Browser (`"f10-engine"`) vs Node.js (`"f10-engine/node"`) Runtime

`init(source?)` is the only async core API; `initSync()`, `initNode()`, probes, formatters, `compile()`, and all `"f10-engine/node"` helpers are synchronous. `"f10-engine"` exports a lazy-init Node wrapper under `"node"` and a browser-safe bundle under `"browser"`/`"default"`. `"f10-engine/node"` exports only the 11 Node host helpers (`initNode`, `compile`, 5 disk loaders, 4 file writers), operating on `"f10-engine"`'s `FontSet`, `ImageAssets`, and `CompiledDocument` classes without re-exporting them.

### WASM Initialization

- **Browser (`"f10-engine"`):** Call `await init(source?)` (omitted `source` fetches sibling WASM) or `initSync(bytes)` before runtime calls.
- **Node.js (`>=22.18.0`):** Importing `"f10-engine"` loads zero WASM upfront; the first runtime call, no-arg `await init()`, or `initNode()` loads bundled WASM synchronously. An explicit `init(source)` or `initSync(bytes)` called first takes precedence.
- **State & errors:** Init is idempotent, concurrent `init()` calls share one promise, and failed init throws `INIT_FAILED` (with `cause`) while allowing retry. `isInitialized()` is side-effect-free. Pre-init calls throw `NOT_INITIALIZED`; calls during in-flight async `init()` throw `INIT_IN_PROGRESS`.

### Compile, Probes, Guards & Node Helpers

- **Probes, guards & formatters (`"f10-engine"` only):** `hasBundledFonts()`, `hasPptxSupport()`, `hasRasterSupport()`, `hasSvgSupport()`, `formatNumber()`, `formatSignedDelta()`, plus guards `isInitialized()`, `isBuiltDocument()`, `isF10Error()`, `isErrorCode()`, `isCoreErrorCode()`, `isRuntimeErrorCode()`, and `isDiagnosticCode()`.
- **Root `compile(input, options?)`:** Auto-loads `FontSet.withBundledLatin()` on plain `DocumentSpec` when `options.fonts` is omitted (`INVALID_FONT` on fontless builds), hydrates `assetBytes` in `BuiltDocument.assets`/`fonts` (respecting `bundledLatin ?? true`), and rejects disk `assetFile`/`fontDir` (`INVALID_VALUE`) in both browser and Node.
- **Node `compile(input, options?)` (`"f10-engine/node"`):** Also hydrates `assetFile` and `fontDir` relative to `baseDir ?? process.cwd()`.
- **Disk loaders (`"f10-engine/node"`):**
  - Font loaders (`loadFontFile`, `loadFonts` with `bundledLatin` default `true`, and `withFallbackFonts`, which takes file paths and stages validation before mutating `fontSet`) reject directories and non-regular files with `INVALID_FONT`.
  - Image loaders: `loadImageFile(images, key, path, opts?)` and `hydrateAssetManifest(manifest, opts?)`.
- **File writers (`"f10-engine/node"`):** `savePdf()`, `saveDebugPdf()`, `savePptx()`, and `savePng(compiled, page, outputPath, options?)` emit bytes before creating missing parent directories and wrap write errors as `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, or `RASTER_EMIT_FAILED` (`cause`; see Section 5 for option forwarding).
- **Handle disposal:** `FontSet`, `ImageAssets`, and `CompiledDocument` implement `Disposable` (idempotent `dispose()`/`[Symbol.dispose]()`; `.disposed` never throws). Calling `using` or `.dispose()` frees Rust/WASM linear memory (`raw.free()`) deterministically instead of waiting on non-deterministic JS `FinalizationRegistry` GC; using a disposed handle throws `HANDLE_DISPOSED`, and forged objects throw `TypeError`.

Blank-path error split (non-string paths always throw `INVALID_VALUE`):

| Error code            | Entrypoints rejecting blank paths                                                                                                                                               |
| :-------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `INVALID_VALUE`       | `assetFile(" ")`, `fontDir(" ")`, `baseDir: " "`, and all 4 `save*` `outputPath` args                                                                                           |
| `INVALID_IMAGE_ASSET` | `loadImageFile`, `hydrateAssetManifest`, and Node `compile()` raw image `{ type: "file", path: " " }`                                                                           |
| `INVALID_FONT`        | `loadFontFile`, `loadFonts`, `withFallbackFonts`, and Node `compile()` raw font `{ type: "file", path: " " }` or `{ type: "dir", path: " " }`, or non-regular/empty-dir targets |

## 5. Upfront Boundary Guards & Serialization (`"f10-engine"`)

- **Strict builder & option guards:**
  - TS spec, layout, chart, and theme builders (attaching `astPath`), plus `BuiltDocument` envelopes, `compile()`, `savePdf()`, and the 5 disk loaders (omitting `astPath`), reject non-plain objects and unknown own keys (even `undefined`) upfront with `F10Error("INVALID_VALUE")` (exception: `BoxStrokeInput` on `box` throws `INVALID_BOX_STROKE`; see `references/primitives-and-layout.md` Section 1 for stroke validation).
  - `saveDebugPdf()`, `savePptx()`, and `savePng()` reject non-plain options in TS (`INVALID_VALUE`), strip `baseDir`, and forward remaining keys to WASM (unknown keys throw `INVALID_JSON`).
  - `CompiledDocument` emit and markdown methods enforce finite numbers in TS (`INVALID_VALUE`) and serialize options via `JSON.stringify` to WASM without an upfront plain-object guard (`INVALID_JSON` on unknown keys, circular/`BigInt` values, or JSON type mismatches, while objects serializing to `{}` such as `Map`, `Set`, `RegExp`, or empty class instances decode as default options).
- **Raw-spec passthrough:** `assertFiniteDocumentSpec()`, `serializeDocumentSpec()`, `document()`'s `themes[*]` passthrough, and raw JSON `compile()` preserve unknown own keys so Rust Pass 1 `deny_unknown_fields` (`INVALID_JSON`) validates them. Cyclic references fail upfront with `INVALID_VALUE`.
- **Finiteness & serialization helpers:**
  - `normalizeFiniteNumber(v, astPath?)` enforces finite `f32` and `normalizeFiniteF64(v, astPath?)` enforces finite `f64`; both normalize `-0 -> 0`.
  - `assertFiniteDocumentSpec(spec)` deep-clones with `-0 -> 0`, drops `undefined` object keys, rejects cycles/non-plain objects/sparse holes/`undefined` array elements/`toJSON` hooks/`bigint`/`function`/`symbol` (`INVALID_VALUE`), and enforces `f64` on chart data/limits/marks and `f32` elsewhere.
  - `serializeDocumentSpec(spec)` runs the same checks read-only before `JSON.stringify` (invoked by `compile()`). `formatMapKey(parent, key)` formats escaped AST map path segments (e.g., `themes["light"]`).
