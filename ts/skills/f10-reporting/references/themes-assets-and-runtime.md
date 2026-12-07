# Themes, Assets, and Runtime Reference

Theme registries, lexical theme switching, `BuiltDocument` asset manifests, image decoding rules, browser vs Node.js WASM runtimes, and pre-serialization helpers.

## 1. `ThemeSpec` & Color Rules

Every entry in `DocumentSpec.themes` is a complete, self-contained `ThemeSpec` (no implicit core theme, palette, or font defaults; map keys across `themes`, `colors`, `fonts`, `textStyles`, and `tableStyles` must be non-empty, not whitespace-only, and free of control characters):

- `colors`: `Readonly<Record<string, string>>`.
  - Keys cannot start with `#` (`INVALID_IDENTIFIER`; control chars -> `CONTROL_CHARACTER`).
  - Values must be case-insensitive `#RRGGBB` or `#RRGGBBAA` hex literals (3/4-digit `#RGB`/`#RGBA` and token aliases rejected with `INVALID_COLOR`; control chars -> `CONTROL_CHARACTER`).
  - Outside `ThemeSpec.colors` (`PageSpec.fill`, nodes, borders, gradients, `textStyles`, `tableStyles`, `chart`), color refs are parsed disjointly: leading `#` -> literal hex (`INVALID_COLOR` if malformed); non-`#` -> token lookup in the active scoped theme (`INVALID_IDENTIFIER` if empty/whitespace, `UNKNOWN_COLOR_TOKEN` if absent; control chars -> `CONTROL_CHARACTER`). Theme-internal refs validate eagerly in Pass 1 against their owning theme.
- `fonts`: `Readonly<Record<string, readonly string[]>>` — ordered fallback font family stacks.
  - Every role stack must contain at least one family (`[]` fails Pass 1 with `INVALID_VALUE`); family names must be non-empty, not whitespace-only, and free of control characters (`INVALID_IDENTIFIER` / `CONTROL_CHARACTER`).
  - Pass 2 validates _every_ family across _all_ `DocumentSpec.themes` in deterministic order against `FontSet` via per-character Unicode lowercase mapping (`UNKNOWN_FONT_FAMILY` at `themes["<id>"].fonts["<role>"][<idx>]`).
- `textStyles`: `Readonly<Record<string, TextStyleSpec>>`:
  - Required: `fontRole`, `size` (`> 0`), `weight` (`u16` `1..=1000`), `leading` (`> 0`, explicit `pt`), `color`.
  - Optional: `italic` (default `false`), `letterSpacing` (default `0`, negative finite `f32` allowed), `strongWeight` (`u16` `1..=1000`; omitted -> `max(current, 700)`), `strongColor`, `linkColor`, `linkUnderline` (default `false`), `tnum` (default `false`; OpenType `'tnum' 1` tabular digits).
- `tableStyles`: `Readonly<Record<string, TableStyleSpec>>` (required field on `ThemeSpec`; `theme()` defaults omitted `tableStyles` to `{}`).
  - Required: `cellPadding` (`>= 0`), `textStyle`.
  - Optional: `headerPadding` (falls back to `cellPadding`), `valign` (`TextAlign`: `"start" | "center" | "end"`, default `"start"`), per-kind `headerValign` / `sectionValign` / `subtotalValign` / `totalValign` (each falls back to `valign`; see `references/tables-and-charts.md`), `headerTextStyle`, `sectionTextStyle`, `subtotalTextStyle`, `totalTextStyle` (each falls back to `textStyle`), fills (`baseFill`, `headerFill`, `stripeFill`, `sectionFill`, `subtotalFill`, `totalFill`), borders (`topRule`, `bottomRule`, `headerRowRule`, `headerBottom`, `rowRule`, `sectionTop`, `sectionBottom`, `subtotalTop`, `subtotalBottom`, `totalTop`, `totalBottom`, `colRule`).
- `chart?`: Optional `ChartThemeSpec`. Validated eagerly in Pass 1 whenever present, and required eagerly in Pass 1 for any `chart` node under that theme (`MISSING_CHART_THEME`, even before layout).
  - Fields: `fontRole`, `series` (`length >= 1`), `actualColor`, `forecastColor`, `positiveColor`, `negativeColor`, `mutedBarColor`, `axisColor`, `gridColor`, `labelColor`, `mutedLabelColor`, `forecastZoneFill`, `legendCardFill`, `legendCardBorder`, `calloutFill`, `referenceLineColor`, `markerHaloColor` (all `*Fill` fields are color ref `string`s, not `FillSpec` objects), `compactThresholds: { narrowWidth, shortHeight }`, `minPlotSize: { width, height }`, `typography: { regular, compact }` where each scale defines `{ tickSize, axisLabelSize, valueSize, legendSize }` (all sizes/thresholds `> 0`; no `titleSize`).

### Lexical Theme Scoping

Override order: `box.theme` overrides `PageSpec.theme`, which overrides `DocumentSpec.defaultTheme` (bidirectional — a nested `box` can switch back to `"light"` inside a `"dark"` page; unknown theme -> `UNKNOWN_THEME`). `PageSpec.theme` activates _before_ `PageSpec.fill`; `box.theme` activates _before_ `box.fill` and `box.stroke`.

### Theme Helpers (`"f10"`)

- `theme(input: ThemeInput): ThemeSpec` — builds canonical `ThemeSpec`, lowering `EdgesInput` and `FillInput` shorthands inside `tableStyles`, deep-cloning/validating finite `f32` values. Rejects non-record entries (including `null`, primitives, arrays) in `textStyles[*]` / `tableStyles[*]` with `F10Error("INVALID_VALUE")` at `textStyles["<k>"]` / `tableStyles["<k>"]`; also rejects `null` on `chart`, direct fields of `textStyles[*]`/`tableStyles[*]`/`chart` (and nested `compactThresholds`/`minPlotSize`/`typography`/`regular`/`compact`), and nested numeric sub-fields with `INVALID_VALUE`; nested `.color: null` inside canonical `tableStyles[*]` fill/gradient-stop/border objects, `null` elements inside `chart.series`/`fonts[role]`, and `colors[*]: null` pass through and fail later in Pass 1 with `INVALID_JSON`; top-level `null` on `colors`/`fonts`/`textStyles`/`tableStyles` and whole-entry `null` in `fonts` throw `TypeError`. Strips unknown keys at top level (`ThemeInput`) and inside `textStyles[*]`, `tableStyles[*]`, `chart`, and nested `EdgesInput`/`FillSpec`/`TableBorderSpec` objects (same stripping applies in `extendTheme` and `appendFallbackFonts`).
- `extendTheme(base: ThemeSpec, patch: ThemePatch): ThemeSpec` — immutable deep-cloned derivation:
  - `colors` merges per key; `fonts` **replaces** the entire family array per patched role (does not append); whole entries in `colors`, `fonts`, `textStyles`, and `tableStyles` cannot be deleted via `null` (non-record entries in `textStyles[*]`/`tableStyles[*]` throw `F10Error("INVALID_VALUE")` symmetrically with `theme()`).
  - Existing `textStyles` and `tableStyles` merge shallowly; setting an optional property to `null` removes it (also silently omitted on newly added entries; setting a required property to `null` throws `INVALID_VALUE`). Newly added entries without `extends` must supply all required fields.
  - Optional `extends?: string` on `TextStylePatch` and `TableStylePatch` clones/inherits from the **post-patch** registry regardless of key insertion order (cycle-guarded memoized DFS using `Set`/`Map` state safe for prototype keys like `"__proto__"`/`"toString"`). An existing key specifying `extends: otherKey` rebases onto `otherKey` instead of `base[k]`, then applies patch overrides and `null` removals. Inherited nested edges/fills/borders are deep-cloned, deterministic key order is preserved (`base` keys updated in place, then new `patch` keys in `Object.keys(patchMap)` order even on forward refs), and `extends` is stripped before returning canonical `ThemeSpec` (never present in Rust IR or `theme()`). Invalid `extends` throws `F10Error` at `textStyles["<k>"].extends` / `tableStyles["<k>"].extends`: `INVALID_VALUE` for non-strings (`null`), blank strings, self-cycles, or multi-hop cycles (attributed to the back-edge entry closing the cycle); `UNKNOWN_TEXT_STYLE` / `UNKNOWN_TABLE_STYLE` for missing or unowned prototype targets.
  - `chart` deep-merges (`compactThresholds`, `minPlotSize`, `typography.regular`, `typography.compact`; `series` replaces wholesale), clears when patched to `null`, or requires all fields when adding `chart` to a chartless base.
- `appendFallbackFonts(base: ThemeSpec, fallbacks: Readonly<Record<string, readonly string[]>>): ThemeSpec` — appends family names to existing font roles using case-sensitive exact deduplication (`stack.includes`), preserving `chart`. Throws `F10Error("UNKNOWN_FONT_ROLE")` (`astPath: fonts["<role>"]`) for unlisted roles.

## 2. Bundled Fonts & Hermetic `FontSet`

Default WASM builds include 3 bundled Latin families (12 static `.ttf` faces, `1,337,336` bytes / `~1,306 KiB`):

- `Instrument Sans`: Regular (`400`), Italic (`400`), Medium (`500`), SemiBold (`600`), Bold (`700`), BoldItalic (`700`).
- `IBM Plex Mono`: Regular (`400`), Bold (`700`).
- `Newsreader 16pt`: Regular (`400`), Italic (`400`), Bold (`700`), BoldItalic (`700`). Works unquoted in `DocumentSpec` JSON; quote as `font-family="'Newsreader 16pt'"` in embedded SVG `<text>` (`16pt` starts with a digit, so `usvg` silently ignores unquoted CSS/SVG identifiers).
- Bundled glyph coverage: Latin prose, numerals, and standard punctuation only; decorative/symbol glyphs such as `★` (`U+2605`) and `☆` (`U+2606`) are unmapped and emit `MISSING_GLYPH` unless a fallback font covering them is registered (or replaced with supported text / vector boxes).

Variable fonts are rejected during `FontSet.register()` with `UNSUPPORTED_VARIABLE_FONT`. Multi-face `.ttc` collections (for example CJK fonts) are supported; register static `.ttf`/`.otf`/`.ttc` bytes. `register()` is atomic and returns only the newly registered faces (throws `EMPTY_FONT_DATA`, `INVALID_FONT`, `UNSUPPORTED_VARIABLE_FONT`, `INVALID_VALUE`, or `FONT_REGISTRY_CAPACITY_EXCEEDED`).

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

`FontFaceInfo`: `{ id: number, blobId: number, faceIndex: number, family: string, weight: number, slant: "normal" | "italic" | "oblique" }`.

`CompiledDocument` snapshots `FontSet` and retains decoded referenced image assets (not the `ImageAssets` handle or unused entries) at compile time, so mutating or disposing either handle afterward does not affect `emitPdf()` or `emitDebugPdf()`.

## 3. Binary Image Assets & `BuiltDocument`

### Supported Formats (sniffed by magic bytes)

- Raster: `PNG`, `JPEG` (strict marker framing + lossless `/DCTDecode` passthrough + TIFF IFD0 `0x0112` EXIF orientation `1..=8`, swapping natural axes on `5..=8`; absent/malformed tags default to `Normal`), `WebP`. `GIF`, empty bytes, zero dimensions, and unrecognized formats are rejected (`INVALID_IMAGE_ASSET`). Full decoded raster size cap: `256 MiB`.
- Vector: `SVG` / `SVGZ` (default-on `svg` WASM feature; query via `hasSvgSupport()`; rejected with `INVALID_IMAGE_ASSET` when disabled). Parsed hermetically against `FontSet` (zero OS fonts; non-`data:` filesystem/external `<image href>` values are silently ignored rather than rejected; embedded `data:` URIs allow `image/png`, `image/jpeg`, `image/jpg`, `image/webp`, `image/svg+xml`, and magic-byte-sniffed `text/plain`, eagerly validated in Pass 2). Applied `<filter>` elements, coordinates outside `-1e9..=1e9` (`0` and negative values allowed), and extents (root/nested viewBox, `<mask>`, `<pattern>`, `<image>` width/height) outside `1e-6..=1e9` fail Pass 2 with `INVALID_IMAGE_ASSET`. Pass 4 placement coordinates exceeding `±1e9` or scales outside `(0, 1e9]` (including underflow to `0`) fail with `PDF_EMIT_FAILED`.
- Deduplication: Referenced assets decode and embed once in deterministic pre-order AST traversal (`UNKNOWN_IMAGE_ASSET` if missing). In `ImageAssets` (and `assetBytes` payloads), unused keys are ignored regardless of insertion order (even if corrupt); however, `compile()` eagerly validates/hydrates every non-`undefined` entry in `BuiltDocument.assets`, so an unused missing/unreadable `assetFile` fails (`INVALID_IMAGE_ASSET` in Node, `INVALID_VALUE` in browser) and an unused malformed `AssetSource` fails (`INVALID_VALUE`).

### `ImageAssets` Handle

```ts
class ImageAssets implements Disposable {
  constructor();
  readonly disposed: boolean;
  insert(key: string, bytes: Uint8Array): void; // validates Uint8Array; lazy storage; duplicate key overwrites
  len(): number;
  isEmpty(): boolean;
  containsKey(key: string): boolean;
  keys(): readonly string[];
  dispose(): void;
  [Symbol.dispose](): void;
}
```

### `BuiltDocument` Envelope (`"f10"`)

```ts
type AssetSource =
  | { readonly type: "bytes"; readonly bytes: Uint8Array }
  | { readonly type: "file"; readonly path: string };

type AssetManifest = Readonly<Record<string, AssetSource>>;

interface BuiltDocument {
  readonly spec: DocumentSpec;
  readonly assets?: AssetManifest;
}
type DocumentInput = DocumentSpec | BuiltDocument;
```

- `assetBytes(bytes: Uint8Array): AssetSource` — validates intrinsic `Uint8Array` (accepts Node `Buffer`, subclasses, cross-realm views; enforces `byteLength <= 0xffff_ffff`; does not clone; rejects forged prototypes, detached buffers, and out-of-bounds resized views with `INVALID_VALUE`).
- `assetFile(path: string): AssetSource` — rejects non-strings and empty/whitespace strings with `INVALID_VALUE` (preserves `path` untrimmed).
- `builtDocument({ spec, assets? }): BuiltDocument` — strips `undefined` asset entries without prototype pollution (does not eagerly validate individual `AssetSource` entries).
- `isBuiltDocument(input: DocumentInput): input is BuiltDocument`.
- Combining non-empty `BuiltDocument.assets` with `options.images` in `compile()` throws `F10Error("INVALID_VALUE")` (empty `assets: {}` or all-`undefined` values are allowed alongside `options.images`).

## 4. Browser (`"f10"`) vs Node.js (`"f10/node"`) Runtime

`init(source?)` (`Promise<void>`) is the **only async** runtime function; `initSync()`, `initNode()`, capability probes, `compile()` (both entrypoints), and all `"f10/node"` disk helpers are **synchronous**.

| API                        | `"f10"` (browser-safe, zero `node:*`)                                                                                                                                                                                                                                                                                          | `"f10/node"` (Node.js `>=22.18.0`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| :------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| WASM init                  | Explicit `await init(source?)` (omitted `source` fetches sibling `f10_wasm_bg.wasm` via `import.meta.url`) or `initSync(bytes: WasmSyncInitInput)` (idempotent; concurrent `init()` shares the promise; failed `init()` allows retry; `initSync` throws plain `Error` if async `init()` is in flight); check `isInitialized()` | Automatic via `initNode(): void` (reads bundled `dist/wasm/f10_wasm_bg.wasm` on first successful init; no-op afterward; throws plain `Error` if async `init()` is in flight)                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Capability probes          | `hasBundledFonts()`, `hasSvgSupport()` (require initialized runtime)                                                                                                                                                                                                                                                           | Import from `"f10"` after `initNode()` / any `"f10/node"` call (not re-exported from `"f10/node"`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `compile(input, options?)` | `options?: { fonts?, images? }`. Defaults `fonts` to temporary `FontSet.withBundledLatin()` (auto-disposed). Hydrates `assetBytes`; rejects `assetFile` (`INVALID_VALUE`)                                                                                                                                                      | `options?: { fonts?, images?, baseDir? }`. Same `fonts` default and conflict rule; hydrates both `assetBytes` and `assetFile` relative to `baseDir ?? process.cwd()` (`INVALID_IMAGE_ASSET` on read failure or blank path)                                                                                                                                                                                                                                                                                                                                                                                     |
| Disk font loaders          | —                                                                                                                                                                                                                                                                                                                              | `loadFontFile(fontSet, filePath, options?: BaseDirOptions): readonly FontFaceInfo[]`, `loadFonts(paths, options?: LoadFontsOptions): FontSet` (`{ bundledLatin?: boolean, baseDir?: string }`, `bundledLatin` default `true`; dispose via `.dispose()` or `using`), `withFallbackFonts(base, fontSet, fallbacks: FallbackFontPaths, options?: BaseDirOptions): ThemeSpec` where `FallbackFontPaths = Readonly<Record<string, string \| readonly string[]>>` (**file paths**, unlike `appendFallbackFonts` family names; atomic staging before mutating `fontSet`; read errors / blank paths -> `INVALID_FONT`) |
| Disk image loaders         | —                                                                                                                                                                                                                                                                                                                              | `loadImageFile(images, key, filePath, options?: BaseDirOptions): void`, `hydrateAssetManifest(manifest, options?: BaseDirOptions): ImageAssets` (dispose via `.dispose()` or `using`; read errors / blank paths -> `INVALID_IMAGE_ASSET`)                                                                                                                                                                                                                                                                                                                                                                      |

- `BaseDirOptions = { readonly baseDir?: string }` resolves relative paths against `baseDir ?? process.cwd()` on all 5 `"f10/node"` disk loaders. Blank-path error-code split: `assetFile("   ")` throws `INVALID_VALUE`; image loaders and `"f10/node"` `compile` raw `{ type: "file", path: "   " }` throw `INVALID_IMAGE_ASSET`; font loaders throw `INVALID_FONT` (non-string paths throw `INVALID_VALUE` everywhere).
- `WasmSyncInitInput = ArrayBuffer | ArrayBufferView`. `init(source?: WasmInitInput)` accepts `string | WasmUrlLike ({ href, toString }) | WasmResponseLike ({ ok, status, statusText, url, arrayBuffer }) | WasmSyncInitInput`.
- All three WASM handles (`FontSet`, `ImageAssets`, `CompiledDocument`) implement `Disposable` (for deterministic cleanup ahead of `wasm-bindgen`'s `FinalizationRegistry` backstops; `dispose()` and `[Symbol.dispose]()` are idempotent no-ops and reading `.disposed` never throws). Calling operational methods or passing handles before init or after disposal throws plain `Error` (not `F10Error`); passing a forged non-instance object throws `TypeError`.

## 5. Pre-Serialization & Numeric Guards (`"f10"`)

- `normalizeFiniteNumber(value: number, astPath?: string): number` — enforces finite `f32` range (`INVALID_VALUE`), normalizes `-0 -> 0`, and returns the unrounded JS `number`.
- `normalizeFiniteF64(value: number, astPath?: string): number` — enforces finite `f64` (`INVALID_VALUE`), normalizes `-0 -> 0`.
- `assertFiniteDocumentSpec(spec: DocumentSpec): DocumentSpec` — deep-clones `spec` with `-0 -> 0` (shared non-cyclic refs allowed), omits `undefined` own enumerable string properties (explicit `undefined` array elements remain and serialize as `null`; **sparse array holes** fail fast via `!Object.hasOwn(value, idx)` with `INVALID_VALUE`), preserves unknown own enumerable string properties (so Rust `deny_unknown_fields` remains authoritative; numbers inside them validate as `f32`), rejects cycles and `bigint`/`function`/`symbol` (`INVALID_VALUE`), enforces `f64` on canonical chart data/limit/mark-value fields and `f32` everywhere else. All 10 chart preset builders plus `pointMarker()`, `growthArrow()`, `callout()`, `lineOverlay()`, `xyPointMarker()`, and `xyCallout()` guard non-object options via `assertObjectInput` and track original `options` references for cycles (`INVALID_VALUE` instead of raw `TypeError`).
- `serializeDocumentSpec(spec: DocumentSpec): string` — runs `assertFiniteDocumentSpec` and `JSON.stringify` (following ECMAScript `OrdinaryOwnPropertyKeys` — canonical array-index keys `"0"`..`"4294967294"` ascending first, then non-index own enumerable string keys in insertion order — and preventing `NaN`/`±Infinity -> null` coercion; invoked automatically by `compile()`).
- `formatMapKey(parent: string, key: string): string` — formats escaped map AST path segments matching `f10-core` (e.g. `themes["light"]`).
