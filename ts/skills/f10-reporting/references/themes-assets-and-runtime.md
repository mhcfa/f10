# Themes, Assets, and Runtime Reference

Theme registries, lexical theme switching, bundled font coverage, `BuiltDocument` asset and font manifests, image decoding, browser vs Node.js WASM runtimes, and upfront builder and serialization guards.

## 1. `ThemeSpec` & Color Rules

Every entry in `DocumentSpec.themes` is a complete, self-contained `ThemeSpec` with no implicit core theme, palette, or font defaults. Map keys across `themes`, `colors`, `fonts`, `textStyles`, and `tableStyles` must be non-blank and free of control characters:

- `colors`: `Readonly<Record<string, string>>`.
  - Keys cannot start with `#` (`INVALID_IDENTIFIER`); values must be `#RRGGBB` or `#RRGGBBAA` hex literals (3/4-digit hex and token aliases fail with `INVALID_COLOR`).
  - Outside `ThemeSpec.colors` (`PageSpec.fill`, nodes, borders, gradients, styles, `chart`), leading `#` parses as literal hex (`INVALID_COLOR` if malformed) and any other non-blank string looks up a token in the active scoped theme (`UNKNOWN_COLOR_TOKEN` if absent). Theme-internal refs validate eagerly in Pass 1 against their owning theme.
- `fonts`: `Readonly<Record<string, readonly string[]>>` ordered fallback stacks.
  - Each role stack must be non-empty (`[]` -> `INVALID_VALUE`), with non-blank control-char-free family names.
  - Pass 2 validates every family across all `DocumentSpec.themes` against `FontSet` via Unicode lowercase matching (`UNKNOWN_FONT_FAMILY` at `themes["<id>"].fonts["<role>"][<idx>]`).
- `textStyles`: `Readonly<Record<string, TextStyleSpec>>`.
  - Required: `fontRole`, `size` (`> 0`), `weight` (`u16` `1..=1000`), `leading` (`> 0`, `pt`), `color`.
  - Optional: `italic` (`false`), `letterSpacing` (`0`, negative `f32` allowed), `strongWeight` (`u16` `1..=1000`; omitted -> `max(current, 700)`), `strongColor`, `linkColor`, `linkUnderline` (`false`), `tnum` (`false`, OpenType `'tnum' 1`).
- `tableStyles`: `Readonly<Record<string, TableStyleSpec>>` (required on `ThemeSpec`; `theme()` defaults omitted `tableStyles` to `{}`).
  - Required: `cellPadding` (`>= 0`), `textStyle`.
  - Optional: `headerPadding` (fallback `cellPadding`), `valign` (`"start" | "center" | "end"`, default `"start"`), per-kind `headerValign`/`sectionValign`/`subtotalValign`/`totalValign` (fallback `valign`), `headerTextStyle`/`sectionTextStyle`/`subtotalTextStyle`/`totalTextStyle` (fallback `textStyle`), fills (`baseFill`, `headerFill`, `stripeFill`, `sectionFill`, `subtotalFill`, `totalFill`), and borders (`topRule`, `bottomRule`, `headerRowRule`, `headerBottom`, `rowRule`, `sectionTop`, `sectionBottom`, `subtotalTop`, `subtotalBottom`, `totalTop`, `totalBottom`, `colRule`).
- `chart?`: Optional `ChartThemeSpec`, validated eagerly in Pass 1 whenever present and required for any `chart` node under that theme (`MISSING_CHART_THEME`).
  - Colors & font: `fontRole`, `series` (`length >= 1`), `actualColor`, `forecastColor`, `positiveColor`, `negativeColor`, `mutedBarColor`, `axisColor`, `gridColor`, `labelColor`, `mutedLabelColor`, `forecastZoneFill`, `legendCardFill`, `legendCardBorder`, `calloutFill`, `referenceLineColor`, `markerHaloColor` (every `*Fill` field is a color ref `string`, not a `FillSpec`).
  - Sizing & typography: `compactThresholds: { narrowWidth, shortHeight }`, `minPlotSize: { width, height }`, and `typography: { regular, compact }` where each scale defines `{ tickSize, axisLabelSize, valueSize, legendSize }` (all `> 0`; no `titleSize`).

```ts
// Starter ChartThemeSpec reference (adjust tokens/sizes to match your theme)
const starterChartTheme: ChartThemeSpec = {
  fontRole: "sans",
  series: ["#1d4ed8", "#0f766e", "#d97706", "#7c3aed", "#64748b"],
  actualColor: "#1d4ed8",
  forecastColor: "#60a5fa",
  positiveColor: "#0f766e",
  negativeColor: "#dc2626",
  mutedBarColor: "#94a3b8",
  axisColor: "#94a3b8",
  gridColor: "#e2e8f0",
  labelColor: "#111827",
  mutedLabelColor: "#64748b",
  forecastZoneFill: "#f1f5f9",
  legendCardFill: "#ffffff",
  legendCardBorder: "#cbd5e1",
  calloutFill: "#f8fafc",
  referenceLineColor: "#dc2626",
  markerHaloColor: "#ffffff",
  compactThresholds: { narrowWidth: 260, shortHeight: 165 },
  minPlotSize: { width: 80, height: 50 },
  typography: {
    regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 7.5, legendSize: 8 },
    compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 6.5, legendSize: 7 },
  },
};
```

### Lexical Theme Scoping

- `box.theme` overrides `PageSpec.theme`, which overrides `DocumentSpec.defaultTheme` (bidirectional, allowing a nested `box` to switch back; unknown theme -> `UNKNOWN_THEME`).
- `PageSpec.theme` activates before `PageSpec.fill`; `box.theme` activates before `box.fill` and `box.stroke`.

### Theme Helpers (`"f10-engine"`)

- `theme(input: ThemeInput): ThemeSpec`: Builds a canonical `ThemeSpec`, lowering `EdgesInput` and `FillInput` shorthands in `tableStyles` and normalizing finite `f32` values.
  - Rejects `null` on direct fields of `textStyles[*]`, `tableStyles[*]`, and `chart` (and nested sub-objects) with `INVALID_VALUE`; `colors[*]: null`, `null` elements inside `fonts[role]` or `chart.series`, and nested `.color: null` inside canonical fill/border objects fail later in Pass 1 with `INVALID_JSON`.
  - Enforces strict plain-object inputs and allowed own-key sets across `ThemeInput`, `textStyles[*]`, `tableStyles[*]`, and `chart` (including nested `compactThresholds`, `minPlotSize`, and `typography.{regular,compact}`), rejecting unknown own keys (including `undefined`-valued ones) and `extends` with `F10Error("INVALID_VALUE")` (`extends` is valid only in `extendTheme()` patches, not `theme()` or `extendTheme()` `base`). `document()` validates canonical `ThemeSpec` inputs without lowering shorthands and preserves unknown keys on `themes[*]` for Rust `deny_unknown_fields`.
- `extendTheme(base: ThemeSpec, patch: ThemePatch): ThemeSpec`: Returns an immutable deep-cloned `ThemeSpec`.
  - `colors` merges per key; `fonts` replaces the entire family array per patched role; whole map entries cannot be deleted via `null`.
  - Existing `textStyles` and `tableStyles` shallow-merge; patching an optional property to `null` removes it (patching a required property to `null` throws `INVALID_VALUE`). Newly added entries without `extends` require all required fields.
  - `extends?: string` on `TextStylePatch` and `TableStylePatch` rebases onto the named style in the post-patch registry regardless of key order (safe for prototype keys like `"__proto__"` and `"toString"`), deep-clones inherited objects, preserves deterministic key order, and omits `extends` from canonical output.
  - Invalid `extends` throws `F10Error` at `textStyles["<k>"].extends` / `tableStyles["<k>"].extends`: `INVALID_VALUE` for non-strings, blank strings, or cycles; `UNKNOWN_TEXT_STYLE` / `UNKNOWN_TABLE_STYLE` for missing targets.
  - `chart` deep-merges (`compactThresholds`, `minPlotSize`, `typography.regular`, `typography.compact`; `series` replaces wholesale), clears when set to `null`, or requires all fields when adding `chart` to a chartless base.
- `appendFallbackFonts(base: ThemeSpec, fallbacks: Readonly<Record<string, readonly string[]>>): ThemeSpec`: Appends family names to existing font roles with case-sensitive deduplication while preserving `chart`. Rejects non-array stacks (no string-splitting) with `INVALID_VALUE` and throws `UNKNOWN_FONT_ROLE` (`astPath: fonts["<role>"]`) for unlisted roles.

## 2. Bundled Fonts & Hermetic `FontSet`

Default WASM builds bundle 3 Latin variable families (6 `.ttf` faces, Roman + Italic each, `~1,682 KiB`):

- `Instrument Sans`: `wdth` `75..=100` (`100`), `wght` `400..=700` (`400`). Covers arrows (`← ↑ → ↓ ↔ ↕ ↖ ↗ ↘ ↙`), `×`, `÷`, `−` (`U+2212`), `‰`, `°`, `§`, `¶`, `€`/`£`/`¥`; omits `±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`, superscripts `¹`/`²`/`³`/`⁰`, `′`/`″`, Greek (`Δ`), `∞`, and geometric markers (`▲`/`▼`/`●`/`■`).
- `JetBrains Mono`: `wght` `100..=800` (`400`), default-on `calt` ligatures (`->`, `<=`, `>=`) with `0.600em` advances. Covers arrows (`U+2190..U+2199`), math/editorial symbols (`±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`), Greek (`Δ` `U+0394`, `α`, `β`, `σ`), `∞`, `√`, `∑`, `∏`, and geometric markers (`▲`/`▼`/`●`/`■`).
- `Newsreader`: `wght` `200..=800` (`400`), `opsz` `6..=72` (`18`); works unquoted in JSON and embedded SVG `<text font-family="Newsreader">`. Covers `±`, `≤`, `≥`, `≈`, `≠`, `†`/`‡`, `¼`/`½`/`¾`, `¹`/`²`/`³`/`⁰`, `′`/`″`, `₹`, `×`, `÷`, `−`, `‰`; omits arrows, Greek (`Δ`), `∞`, and geometric markers.
  - At small sizes (`< 12pt`), auto-bound `opsz` thickens hairlines for legibility, so prefer `weight` or `strongWeight` `600` for crisp editorial bold instead of `700`.
- Cross-family fallback:
  - Append bundled families via `ThemeSpec.fonts` or `appendFallbackFonts(base, { sans: ["JetBrains Mono"], serif: ["Instrument Sans", "JetBrains Mono"] })` to cover per-family gaps without extra font files.
  - Register a fallback font (or use vector/text substitutes) for symbols absent from all 3 bundled families: `‱`, `∆` (`U+2206`, vs Greek `Δ` `U+0394`), `✓`/`✗`, `★`/`☆`, and `≪`/`≫`.
- Font formats & `register()`: Supports static and variable TrueType (`glyf`/`gvar`) and OpenType (`CFF2`) in `.ttf`/`.otf`/`.ttc`/`.otc`. Core runs and embedded SVGs resolve `wght`/`wdth`/`ital`/`slnt` plus automatic `opsz` (bound to effective font size) and embed subsetted static PDF CIDFonts (`CFF2` -> `CIDFontType2`). `register()` is atomic, rejects malformed `fvar` tables (`INVALID_FONT`), returns newly registered faces, and throws `EMPTY_FONT_DATA`, `INVALID_FONT`, `INVALID_VALUE`, or `FONT_REGISTRY_CAPACITY_EXCEEDED`.

```ts
class FontSet implements Disposable {
  constructor(); // empty registry
  static withBundledLatin(): FontSet; // throws INVALID_FONT if built without bundled-fonts
  readonly disposed: boolean;
  register(bytes: Uint8Array): readonly FontFaceInfo[];
  blobCount(): number;
  faceCount(): number;
  hasFamily(name: string): boolean;
  familyNames(): readonly string[];
  faces(): readonly FontFaceInfo[];
  dispose(): void;
  [Symbol.dispose](): void;
}
```

- `FontFaceInfo`: `{ id, blobId, faceIndex, family, weight, slant: "normal" | "italic" | "oblique", axes?: readonly FontAxisInfo[] }` (`axes` omitted on static faces; `FontAxisInfo`: `{ tag, min, default, max }`).
- Snapshot semantics: `CompiledDocument` snapshots `FontSet` and retains decoded referenced images at compile time, so mutating or disposing `FontSet` or `ImageAssets` afterward never affects emission.

## 3. Binary Assets, `FontSource` & `BuiltDocument`

### Supported Formats (Sniffed by Magic Bytes)

- Raster: `PNG`, `JPEG` (strict marker framing, lossless `/DCTDecode` passthrough, EXIF orientation `1..=8` swapping natural axes on `5..=8`; absent/malformed tags default to normal), and `WebP`. `GIF`, empty bytes, zero dimensions, and unrecognized formats fail with `INVALID_IMAGE_ASSET`. Decoded raster cap is `256 MiB`.
- Vector (`SVG` / `SVGZ`, query `hasSvgSupport()`, `INVALID_IMAGE_ASSET` when disabled):
  - Parsed hermetically against `FontSet` with zero OS fonts; generic families (`sans-serif`, `serif`, `monospace`) are unmapped.
  - Set an explicit single `font-family` per `<text>`/`<tspan>` when mixing scripts, symbols, or `.ttc` collections, because SVG fallback ignores secondary families in `font-family` stacks and scans registered faces in load order.
  - External/filesystem `<image href>` values are ignored; embedded `data:` URIs allow `image/png`, `image/jpeg`, `image/jpg`, `image/webp`, `image/svg+xml`, and magic-byte-sniffed `text/plain` (validated eagerly in Pass 2).
  - Pass 2 rejects applied `<filter>` elements, coordinates outside `-1e9..=1e9`, and extents outside `1e-6..=1e9` (`INVALID_IMAGE_ASSET`). Pass 4 rejects placement coordinates exceeding `±1e9` or scales outside `(0, 1e9]` (`PDF_EMIT_FAILED`).
- Deduplication & unused keys:
  - Referenced assets decode and embed once in deterministic pre-order AST traversal (`UNKNOWN_IMAGE_ASSET` if missing); unused keys in `ImageAssets` (or `assetBytes` bytes) are ignored even if corrupt.
  - `compile()` eagerly validates and hydrates every non-`undefined` entry in `BuiltDocument.assets`, so an unused missing `assetFile` or malformed `AssetSource` still fails upfront. For PPTX media/SVG transcoding, see `references/diagnostics-and-cli.md`.

### `ImageAssets` & `BuiltDocument`

```ts
class ImageAssets implements Disposable {
  constructor();
  readonly disposed: boolean;
  insert(key: string, bytes: Uint8Array): void; // lazy storage; duplicate key overwrites
  len(): number;
  isEmpty(): boolean;
  containsKey(key: string): boolean;
  keys(): readonly string[];
  dispose(): void;
  [Symbol.dispose](): void;
}

type AssetSource =
  | { readonly type: "bytes"; readonly bytes: Uint8Array }
  | { readonly type: "file"; readonly path: string };
type FontSource = AssetSource | { readonly type: "dir"; readonly path: string };
type AssetManifest = Readonly<Record<string, AssetSource>>;
interface BuiltDocument {
  readonly spec: DocumentSpec;
  readonly assets?: AssetManifest;
  readonly fonts?: readonly FontSource[];
  readonly bundledLatin?: boolean;
}
type DocumentInput = DocumentSpec | BuiltDocument;
```

- `assetBytes(bytes: Uint8Array): AssetSource`: Validates an intrinsic `Uint8Array` (accepts Node `Buffer`, subclasses, and cross-realm views up to `0xffff_ffff` bytes without cloning; rejects forged prototypes, detached buffers, and resized out-of-bounds views with `INVALID_VALUE`). Usable in both `BuiltDocument.assets` and `BuiltDocument.fonts`.
- `assetFile(path: string): AssetSource`: Rejects non-strings and empty/whitespace strings (`INVALID_VALUE`) and preserves `path` untrimmed. Usable in both `BuiltDocument.assets` and `BuiltDocument.fonts` (in `fonts`, Node enforces a regular file via `statSync().isFile()` and fails fast with `INVALID_FONT` otherwise).
- `fontDir(path: string): Extract<FontSource, { readonly type: "dir" }>`: Rejects non-strings and empty/whitespace strings (`INVALID_VALUE`) and preserves `path` untrimmed. Valid only in `BuiltDocument.fonts` (never `BuiltDocument.assets`); Node loads top-level `.ttf`/`.otf`/`.ttc`/`.otc` regular files in deterministic UTF-16 order (non-recursive, requiring `>= 1` font file; fails fast with `INVALID_FONT` otherwise).
- `builtDocument({ spec, assets?, fonts?, bundledLatin? }): BuiltDocument`: Enforces plain objects and the exact `{"spec", "assets", "fonts", "bundledLatin"}` envelope, omits own properties when top-level `assets`/`fonts`/`bundledLatin` are `undefined`, strips `undefined` asset map entries without prototype pollution, shallow-copies dense `Array` `fonts` (rejecting sparse holes or `undefined` elements with `INVALID_VALUE`), and enforces `boolean` for `bundledLatin`.
- `isBuiltDocument(input: unknown): input is BuiltDocument`: Returns `true` iff `input` is a plain object with an own plain-object `spec` property.
- Strict envelopes & conflict rules: `compile()`, `checkVideo()`, `renderVideo()`, and `hydrateAssetManifest()` enforce exact own-key envelopes on `BuiltDocument` (`{"spec", "assets", "fonts", "bundledLatin"}`), `AssetSource` (`{"type", "bytes"}` / `{"type", "path"}`), and `FontSource` (`{"type", "dir", "path"}`), rejecting extra keys (`INVALID_VALUE`). Programmatically combining non-empty `BuiltDocument.assets` with `options.images`, or combining `BuiltDocument` with non-empty `fonts` or explicit `bundledLatin !== undefined` with `options.fonts`, throws `INVALID_VALUE` (empty `assets: {}` or empty `fonts: []` with `bundledLatin: undefined` remain allowed alongside options). Temporary `FontSet` and `ImageAssets` handles hydrated from `BuiltDocument` always dispose in `finally`, including on disk, decode, or compile errors.

## 4. Browser (`"f10-engine"`) vs Node.js (`"f10-engine/node"`) Runtime

`init(source?)` (`Promise<void>`) is the only async runtime API; `initSync()`, `initNode()`, probes, formatters, `compile()`, and all `"f10-engine/node"` disk helpers are synchronous. Package `"."` exports a lazy-init Node wrapper under `"node"` and a browser-safe bundle (zero `node:*` imports) under `"browser"`/`"default"`, sharing identical `FontSet`, `ImageAssets`, and `CompiledDocument` class identities across `"f10-engine"` and `"f10-engine/node"` (the storyboard/video API lives on `"f10-engine/video"`).

### WASM Initialization

- Browser (`"f10-engine"`): Call `await init(source?)` (omitted `source` fetches sibling `f10_wasm_bg.wasm`) or `initSync(bytes: WasmSyncInitInput)` first. `WasmSyncInitInput = ArrayBuffer | ArrayBufferView`; `WasmInitInput` adds `string`, `WasmUrlLike ({ href, toString })`, and `WasmResponseLike ({ ok, status, statusText, url, arrayBuffer })`.
- Node.js (`"f10-engine"` and `"f10-engine/node"`): Importing `"f10-engine"` registers a lazy `initNode` hook without loading WASM at import time; the first runtime call (or no-arg `await init()`, or `initNode()`) loads bundled `dist/wasm/f10_wasm_bg.wasm` synchronously. An explicit `init(source)` or `initSync(bytes)` called first takes precedence.
- State & errors:
  - Init is idempotent, concurrent `init()` calls share one promise, and failed init throws/rejects `F10Error("INIT_FAILED")` (with `cause`) while allowing retry.
  - `isInitialized()` is side-effect-free (`false` until first runtime call or explicit init). Pre-init calls throw `NOT_INITIALIZED`; calling `initSync()`, `initNode()`, or any runtime API during in-flight async `init()` throws `INIT_IN_PROGRESS`.

### Compile, Probes & Formatters

- Probes, guards & formatters (`"f10-engine"` only, not re-exported by `"f10-engine/node"`): `hasBundledFonts()`, `hasPptxSupport()`, `hasRasterSupport()`, `hasSvgSupport()`, `formatNumber(value, format?)`, and `formatSignedDelta(value, format?)`.
- Root `compile(input, options?: { fonts?, images? })`: Hydrates `assetBytes` in `BuiltDocument.assets` and `BuiltDocument.fonts` (respecting `BuiltDocument.bundledLatin ?? true`, auto-disposing temporary handles) and rejects disk `assetFile` and `fontDir` (`INVALID_VALUE`) uniformly in browser and Node.
- Node `compile(input, options?: { fonts?, images?, baseDir? })` (`"f10-engine/node"`): Hydrates `assetBytes`, `assetFile`, and `fontDir` across `BuiltDocument.assets` and `BuiltDocument.fonts` relative to `baseDir ?? process.cwd()` (`INVALID_IMAGE_ASSET` on image read error or blank path; `INVALID_FONT` on font read error, non-regular file, non-dir/empty `fontDir`, or blank path).

### Node.js Disk Loaders & Writers (`"f10-engine/node"`, Node `>=22.18.0`)

- `loadFontFile(fontSet, filePath, options?: BaseDirOptions): readonly FontFaceInfo[]`: Reads and registers one font file into `fontSet`.
- `loadFonts(paths, options?: { bundledLatin?: boolean, baseDir?: string }): FontSet`: Loads font files into a fresh `FontSet` (`bundledLatin` defaults to `true`; dispose via `using` or `.dispose()`).
- `withFallbackFonts(base, fontSet, fallbacks: Record<string, string | readonly string[]>, options?: BaseDirOptions): ThemeSpec`: Takes file paths (not family names), stages multi-file validation before mutating `fontSet`, and returns a new `ThemeSpec` with discovered families appended.
- `loadImageFile(images, key, filePath, options?: BaseDirOptions): void`: Reads an image file and inserts it into `images`.
- `hydrateAssetManifest(manifest, options?: BaseDirOptions): ImageAssets`: Hydrates mixed `assetBytes`/`assetFile` manifests into a fresh `ImageAssets` handle (dispose via `using` or `.dispose()`).
- `savePdf(compiled, outputPath, options?: BaseDirOptions): void`, `saveDebugPdf(compiled, outputPath, options?: DebugPdfOptions & BaseDirOptions): void`, `savePptx(compiled, outputPath, options?: PptxOptions & BaseDirOptions): void`, `savePng(compiled, page, outputPath, options?: SavePngOptions): void`: Validate liveness and non-blank `outputPath`, emit bytes before creating missing parent directories recursively, and wrap write failures as `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, or `RASTER_EMIT_FAILED` with `cause`. `savePng` (`SavePngOptions = RasterOptions & BaseDirOptions`) delegates directly to `compiled.emitPng(page, rasterOptions)`.

### Options, Path & Handle Validation

- Strict options objects: `compile` (root and Node), `savePdf`, and all 5 disk loaders enforce plain objects with only allowed own keys, non-blank string `baseDir`, and boolean `bundledLatin` (`INVALID_VALUE`).
- Pass-through emitter options: `saveDebugPdf`, `savePptx`, and `savePng` validate `options` as a plain object and `baseDir` as a non-blank string (`INVALID_VALUE`), strip `baseDir`, and forward remaining own enumerable keys to WASM (`emitDebugPdf` / `emitPptx` / `emitPng`), where unknown keys fail with `INVALID_JSON` (`savePng` and `compiled.emitPng()`/`emitFrame()` render static resting frames).
- Blank-path error-code split (non-string paths always throw `INVALID_VALUE`):
  - `INVALID_VALUE`: `assetFile("   ")`, `fontDir("   ")`, `baseDir: "   "`, `savePdf`, `saveDebugPdf`, `savePptx`, `savePng`.
  - `INVALID_IMAGE_ASSET`: `loadImageFile`, `hydrateAssetManifest`, and Node `compile()` raw `{ type: "file", path: "   " }` in `assets`.
  - `INVALID_FONT`: `loadFontFile`, `loadFonts`, `withFallbackFonts`, and Node `compile()` raw `{ type: "file" | "dir", path: "   " }` or non-file/non-dir/empty-dir targets in `fonts`.
- Handle disposal: `FontSet`, `ImageAssets`, and `CompiledDocument` implement `Disposable` (`dispose()` and `[Symbol.dispose]()` are idempotent; `.disposed` never throws). Calling methods on or passing disposed handles throws `F10Error("HANDLE_DISPOSED")` (no `astPath`); forged non-instance objects throw `TypeError`.

## 5. Boundary Guards & Pre-Serialization (`"f10-engine"`)

- Upfront boundary validation:
  - Every TS builder and sub-spec normalizer (`document`, `page`, containers, `diagram`, `port`, `edge`, `bus`, `busBranch`, `elbowRoute`, `corridorRoute`, `ratioBend`, `offsetBend`, `connectorLabel`, leaves, table/list/inline/gradient/border/track/slot helpers, `chart`, `exhibit`, all 17 chart presets, series/item/mark builders, `theme`, `extendTheme`, `appendFallbackFonts`, `EdgesInput`, `BuiltDocument`/`AssetSource`/`FontSource`/`fontDir`, and runtime/Node options) enforces plain-object/array inputs and exact allowed own-key sets upfront with `F10Error("INVALID_VALUE")` (naming the unexpected key, `astPath`, and deterministic `(expected one of: ...)` list—never raw `TypeError` or silent `null`/extra-key stripping; known optional keys set to `undefined` remain valid no-ops, while unknown own keys fail even when `undefined`).
  - `BoxStrokeInput` / `StrokeSideSpec` objects continue throwing `F10Error("INVALID_BOX_STROKE")` on unknown keys, mixed uniform/per-side keys, or invalid side specs.
  - Plain-object guards accept standard, null-prototype, and cross-realm plain objects while rejecting `Date`, `Map`, `Set`, `RegExp`, `Uint8Array`, arrays, primitives, and custom class instances (`INVALID_VALUE`).
  - Raw-spec validation and serialization (`assertFiniteDocumentSpec()`, `serializeDocumentSpec()`, `document()`'s `themes[*]` canonical passthrough, and raw JSON `compile()`) preserve unknown own keys so Rust Pass 1 `deny_unknown_fields` (`INVALID_JSON`) catches raw JSON/unbuilt specs; cyclic references fail upfront with `F10Error("INVALID_VALUE")` in chart/mark/sub-spec builders and across the entire document in `assertFiniteDocumentSpec()`, `serializeDocumentSpec()`, and `compile()`.
- `normalizeFiniteNumber(value: number, astPath?: string): number`: Enforces finite `f32` range (`INVALID_VALUE`), normalizes `-0 -> 0`, and returns the unrounded JS number.
- `normalizeFiniteF64(value: number, astPath?: string): number`: Enforces finite `f64` (`INVALID_VALUE`) and normalizes `-0 -> 0`.
- `assertFiniteDocumentSpec(spec: DocumentSpec): DocumentSpec`: Deep-clones `spec` with `-0 -> 0`, omits `undefined` own object properties (explicit `undefined` array elements remain `undefined` and serialize as `null`), rejects non-plain objects, cycles, sparse array holes, `toJSON` hooks (own, inherited, or non-enumerable), and `bigint`/`function`/`symbol` (`INVALID_VALUE`), checks `f64` on chart data/limit/mark-value fields and `f32` elsewhere, and preserves unknown own keys for Rust `deny_unknown_fields`.
- `serializeDocumentSpec(spec: DocumentSpec): string`: Runs a zero-clone read-only finiteness walk plus `JSON.stringify` (invoked automatically by `compile()`), enforcing the exact same checks as `assertFiniteDocumentSpec` (including `toJSON` hook rejection) and preserving unknown own keys for Rust `deny_unknown_fields`.
- `formatMapKey(parent: string, key: string): string`: Formats escaped AST map path segments matching `f10-core` (for example `themes["light"]`).
