# Structured Video and Storyboards Reference

Author audio-driven narrated MP4 briefings and `.srt`/`.vtt` sidecars from `f10` slide decks using `"f10-engine/video"` and the `f10 video` CLI.

## 1. Mental Model, Entrypoints & Target Join

Keep layout and motion separate: author fixed-page slides as a canonical `DocumentSpec` and pair them with a declarative `StoryboardSpec` free of hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically.

### Single-Source & Video-First Authoring

- Animate any single-source PDF/PPTX document directly into narrated video (portrait US Letter, A4, `4:5`, or `16:9` decks) without adding burned-in caption gutters, or author dedicated video-first decks sharing structured data, theme objects, chart builders, and formatting helpers.
- Attach `NodeSpec.id` to structural regions (cards, exhibits, charts, tables, diagrams) and inline `span({ id })` to key prose phrases or numbers so `zoom`, page-level `highlight` spotlighting, `emphasisBox`, `revealChart`, and `draw` guide viewer attention progressively across dense or widescreen layouts without altering print PDF/PPTX bytes.

### Package Entrypoints (`"f10-engine/video"`)

- In browsers or pure-JS pipelines, import from `"f10-engine/video"` (`"browser"` export -> `dist/video/index.js`). It exposes 10 browser-safe ES2023 runtime values (`storyboard`, `scene`, `beat`, `target`, `VIDEO_PRESETS`, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, `isVideoAuditDiagnosticCode`, `formatVideoAuditText`, `formatSrt`, `formatVtt`) and 39 types, with zero `node:*`, DOM, or FFmpeg dependencies and zero WASM loading on import.
- In Node.js (`>=22.18.0`), import from `"f10-engine/video"` (`"node"`/`"default"` export -> `dist/node/video/index.js`). It re-exports all 10 browser values with exact `Object.is` parity and all 39 browser types, plus 6 Node runtime values (`checkVideo`, `renderVideo`, `VIDEO_ERROR_CODES`, `VideoError`, `isVideoError`, `isVideoErrorCode`) and 17 Node types (16 values / 56 types total), without eagerly initializing WASM on import.

### Slide-to-Storyboard Join Contract

- Assign a unique `PageSpec.id` to every animated slide and match each `scene.pageId` to that ID (`UNKNOWN_PAGE_ID` if absent).
- Attach page-unique `NodeSpec.id` values to structural regions and page-unique `span({ id })` values to inline prose phrases you may target across one or more storyboards (`references/primitives-and-layout.md`). Unused named nodes on referenced pages are always reported in `videoReport.unreferencedTargets`; advisory `UNREFERENCED_TARGET` warnings stay silent by default and are opt-in via `thresholds: { warnUnreferencedTargets: true }`.
- When targeting a `chart()` or `image()` leaf by `id`, pass `{ id }` alone and wrap it in an outer `box({ height, ... }, chart(spec, { id }))`. Never combine `BoxWrapperOptions` with `id` on `chart()` or `image()`, because that places `id` on the outer `box` and hides chart/image sub-targets.

## 2. Storyboard DSL, Defaults & Presets

Build storyboards with `storyboard(input)`, `scene(input)`, and `beat(input)`. Every builder validates plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` on malformed input and returning deep-frozen specs.

- `SceneTransitionInput`: Pass `"cut"`, `"fade"`, `{ type: "cut" }`, `{ type: "fade", durationSec? }`, or `{ type: "slide", direction: "left" | "right" | "up" | "down", durationSec? }`.
- `StoryboardDefaultsSpec`: Configure `beatPauseSec` (`0.35`), `sceneEndPauseSec` (`0.6`), `transitionDurationSec` (`0.35`), `dimOpacity` (`0.25`), `releaseDurationSec` (`0.25`), `emphasisColor` (`"#0F766E"`), and `emphasisWashColor` (`"#F5C54259"`).
- `StoryboardSpec.video` (`storyboard.video`): Optional canvas configuration accepting a preset name from `VIDEO_PRESETS` or a plain `{ widthPx, heightPx, fps }` `VideoConfig` (canonicalized and deep-frozen by `storyboard()`). Domain bounds (even edges in `[2, 16384]`, `<= 256 MiB`, `fps` integer in `[1, 120]`) validate in `validateVideoConfig()` as `INVALID_VIDEO_CONFIG`.
- `StoryboardMusicSpec` (`storyboard.music`): Attach an optional background music bed (`file`, resolved relative to `baseDir`; `volumeDb` in `[-60, 12]` default `-6`; `duckDb` in `[-48, 0]` default `-8` [`0` disables ducking]; `fadeInSec` default `0.5`; `fadeOutSec` default `1.5`; `loop` default `true`; `startOffsetSec` default `0`; `duckAttackSec` default `0.25`; `duckReleaseSec` default `0.6`; `duckHoldSec` default `1.0`). Author music solely in `StoryboardSpec` (adjust programmatically via object spread `{ ...sb, music: ... }`).
- `targetDurationSec`: Set an optional whole-video duration budget in seconds (`DURATION_BUDGET_EXCEEDED` warning when exceeded).

### Default Page-Aspect Canvas & `VIDEO_PRESETS` (4 Presets)

- Omitting `storyboard.video` derives default canvas dimensions from the first referenced scene's resolved page aspect ratio (falling back to `targets.pages[0].size`, then `1080p` / draft `1280x720@15`): `1080px` short edge @ `30fps` for final (`720px` short edge @ `15fps` for draft), rounded to positive even integers and clamped within `16_384px` per edge and `256 MiB` RGBA8 (`960x540pt -> 1920x1080`, `540x675pt -> 1080x1350`, US Letter `612x792pt -> 1080x1398`, A4 `595.28x841.89pt -> 1080x1528`).
- Set `storyboard.video` to a `VIDEO_PRESETS` name or `{ widthPx, heightPx, fps }` to specify an explicit canvas (under `quality: "draft"` / `--draft`, any valid `storyboard.video` automatically downscales to aspect-preserved `<= 720px` short edge and `<= 15fps`, while invalid dimensions pass through verbatim to emit `INVALID_VIDEO_CONFIG`):

| Preset          | Resolution  | FPS  |
| :-------------- | :---------- | :--- |
| `1080p`         | `1920x1080` | `30` |
| `vertical1080p` | `1080x1920` | `30` |
| `square1080p`   | `1080x1080` | `30` |
| `portrait4x5`   | `1080x1350` | `30` |

```ts
import { beat, scene, storyboard, target } from "f10-engine/video";

export default storyboard({
  voice: { provider: "gemini", model: "gemini-3.8-flash-tts", voiceId: "Kore" },
  pronunciations: { ARR: "annual recurring revenue", YoY: "year over year" },
  targetDurationSec: 30,
  scenes: [
    scene({
      pageId: "revenue",
      transition: { type: "slide", direction: "left" },
      beats: [
        beat({
          id: "rev-grow",
          caption: "FY26E ARR rises 28% YoY to $420M.",
          actions: [{ effect: "revealChart", target: target.node("rev-chart") }],
        }),
        beat({
          id: "rev-focus",
          caption: "FY26E adds $92M on enterprise deals.",
          say: "Fiscal year twenty-six adds ninety-two million dollars from enterprise deals.",
          actions: [
            { effect: "zoom", target: target.node("rev-card"), until: "sceneEnd" },
            {
              effect: "highlight",
              target: target.node("rev-card"),
              dimOpacity: 0.3,
              padding: 6,
              radius: 8,
              until: "sceneEnd",
            },
            {
              effect: "draw",
              target: target.mark("rev-chart", { kind: "growthArrow", index: 0 }),
            },
            { effect: "highlight", target: target.bar("rev-chart", "FY26E"), until: "sceneEnd" },
          ],
        }),
      ],
    }),
  ],
});
```

## 3. Typed Target Selectors (`target` Namespace, 30 Methods)

Use the frozen `target` namespace (`Object.isFrozen(target) === true`) instead of string heuristics. Call `compiled.targets()` (`references/diagnostics-and-cli.md`) to inspect exact page IDs, node IDs, inline span IDs, SVG element IDs, labels, and indices before writing selectors.

### Node, Inline Span, SVG Element, Chart Role & Sankey Path (5)

- `target.node(id)`: Targets any named node on the scene's page.
- `target.span(id)`: Targets any named inline `span({ id })` on the scene's page across `emphasisBox`, page-level `highlight`, and `zoom` (rejected on entrance actions and empty-rect spans with `INCOMPATIBLE_ACTION_TARGET`).
- `target.svgElement(id, elementId)`: Targets a uniquely named SVG `<g>`, `<path>`, `<text>`, or `<image>` element inside a named SVG `image` node (`elementId` must be non-empty). Non-image nodes, raster images, and missing IDs emit `UNKNOWN_TARGET`; IDs reported in `duplicateSvgIds` emit `AMBIGUOUS_TARGET`.
- `target.chartRole(id, role)`: Targets a chart layer (`"chrome" | "data" | "mark"`).
- `target.sankeyPath(id, nodes)`: Pure-TS composite selector over a forward sequence of at least 2 Sankey nodes (`readonly (string | SankeyNodeSelector)[]`; bare strings lower to `{ nodeId }`, while raw JSON requires canonical `{ nodeId } | { label }` entries). Supports `revealChart`, `reveal`, and `highlight` (emits `INCOMPATIBLE_ACTION_TARGET` on `draw`, `revealRows`, `emphasisBox`, and `zoom`); non-Sankey charts, missing nodes, or missing/reversed/self consecutive links emit `UNKNOWN_TARGET`, and duplicate node labels emit `AMBIGUOUS_TARGET`.

### Chart Sub-Targets (16)

Every chart selector accepts an optional trailing `part?: ChartPart` (`"shape" | "stroke" | "connector" | "marker" | "arrowhead" | "leader" | "label" | "backdrop"`):

- Single, grouped & stacked bars: `target.bar(id, category, part?)`, `target.groupedBar(id, { category, series }, part?)`, `target.stackedSegment(id, { category, series }, part?)`, `target.stackCategory(id, category, part?)`, `target.bridgeStep(id, step, part?)`.
- Lines, areas, ranges & XY: `target.series(id, series, part?)`, `target.range(id, range, part?)`, `target.xyPoint(id, { series, point }, part?)`.
- Polar & treemaps: `target.slice(id, slice, part?)`, `target.donutCenter(id, part?)`, `target.tile(id, item | { group?, item }, part?)`, `target.treemapGroup(id, group, part?)`.
- Sankey & marks: `target.sankeyStage(id, stage, part?)`, `target.sankeyNode(id, nodeId | { nodeId } | { label }, part?)` (bare string lowers to `{ nodeId }`; raw JSON requires `{ nodeId } | { label }`), `target.sankeyLink(id, { sourceId, targetId }, part?)`, `target.mark(id, markIndex | { kind, index? } | { label, kind? }, part?)`.

### Table, List & Diagram Selectors (9)

- Tables & lists (5): `target.tableHeaderRow(id, row)`, `target.tableBodyRow(id, row)`, `target.tableColumn(id, column)`, `target.tableCell(id, { row, column, section? })` (`section?: "body" | "header"`, default `"body"`; spanned `colSpan > 1` columns canonicalize to the owning cell's `colStart`), `target.listItem(id, item)`.
- Diagrams (4): `target.diagramAnchor(id, anchor)`, `target.diagramConnector(id, connector)`, `target.diagramBusBranch(id, connector, branch)`, `target.diagramConnectorLabel(id, { connector, branch?, label })`.
- Canonical sub-selectors: `DiagramConnectorSelector` accepts a 0-based `number` index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `DiagramLabelSelector` accepts a 0-based `number` index or `{ elementId }`. Legacy `{ by }` wrappers and conflicting key combinations throw `F10Error("INVALID_VALUE")`.

### `IndexOrName` Resolution Rules

- Pass a 0-based integer for positional selection; out-of-range indices emit `UNKNOWN_TARGET`.
- Pass a string for exact case-sensitive matching against `categories`, `series`, `firstCellText`, `headerText`, list item text, or bus `toAnchor`; zero matches emit `UNKNOWN_TARGET` and 2+ matches emit `AMBIGUOUS_TARGET`.
- On `groupedTreemap`, pass `{ group, item }` for numeric tile indices; omit `group` only when the string `item` label is unique across all groups.

## 4. Motion Vocabulary (7 Actions) & Transitions

### Scene-Entry Visibility & Entrance Rules

- Targets owned by any entrance action start hidden at scene entry until that entrance begins; untargeted nodes remain visible from frame 0.
- Give each target at most one entrance per scene. Overlapping container and leaf entrances—including whole-SVG `node` with `svgElement`, ancestor with descendant `svgElement`, or overlapping entries across `targets[]`—emit `DUPLICATE_ENTRANCE`.
- On `target.sankeyPath(...)` entrances (`revealChart` or `reveal`) in beat `b`, follow the DAG-frontier shared-node rule: `sankeyLink`s keep strict single-entrance ownership, while any `sankeyNode` already entered as a whole node (`part` omitted) in a strictly earlier beat (`< b`, via `sankeyPath`, `sankeyNode`, or `sankeyStage`) skips cleanly as an already-visible anchor with zero dead delay. Same-beat node reuse, partial-part earlier-beat overlap, direct `sankeyNode`/`sankeyStage` re-entry, and paths with zero unentered items emit `DUPLICATE_ENTRANCE`.
- Schedule every attention action at or after its target's entrance start to avoid `ATTENTION_BEFORE_ENTRANCE`, and finish entrances before the beat end or transition start to avoid `ACTION_EXCEEDS_BEAT`.

### Entrances (4)

All 4 entrance actions accept mutually exclusive `target` or non-empty `targets[]` (matching `highlight` and `zoom` symmetry; `{ effect, targets: [X], ...opts }` matches `{ effect, target: X, ...opts }` bit-for-bit):

- `reveal`: Fades and translates (`from?: "none" | "up" | "down" | "left" | "right"`, `staggerSec?` default `0` [parallel by default; set `> 0` to cascade `targets[]`], `delaySec?`, `durationSec?` default `0.45`; fixed `12pt` travel when `from !== "none"`) on any node, sub-target (including `target.svgElement(id, elementId)`), or `target.sankeyPath(id, nodes)` (fading/translating all unentered path members together as one unit while skipping earlier-beat anchors), excluding `target.span(id)` (`INCOMPATIBLE_ACTION_TARGET`).
- `revealRows`: Staggered row entrance (`includeHeader?` default `false`, `staggerSec?` `0.06`, `delaySec?`, `durationSec?` `0.35`; fixed `8pt` travel, flat DFS item order on `list`) on one or more `table`/`list` nodes, table rows, or `listItem` targets, advancing a sequential stagger slot across `targets[]`.
- `revealChart`: Polymorphic semantic chart entrance (`order?: "category" | "series"`, `staggerSec?`, `delaySec?`, `durationSec?`) across all 17 chart presets on whole-chart `target.node(id)`, any of the 15 data sub-target kinds with `part` omitted, or `target.sankeyPath(id, nodes)` (rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes with `INCOMPATIBLE_ACTION_TARGET`). Keeps `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0 (compose `reveal(target.chartRole(id, "chrome"))` separately if needed).
  - Multi-target `targets[]` scheduling: Target `k` starts at `tStart + k * targetStagger`, where `targetStagger = action.staggerSec ?? DEFAULT_REVEAL_CHART_TIMING[firstPreset].staggerSec` (`0` starts all targets concurrently), while each target uses its own preset defaults, per-chart auto-mark late-fade window, and per-chart stacked-category ownership.
  - `order?: RevealChartOrder` (`"category" | "series"`): Valid strictly on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (every element in `targets[]` must satisfy the guard; emits `INCOMPATIBLE_ACTION_TARGET` otherwise).
  - Per-preset defaults `(durationSec, staggerSec)` & choreography:
    - Bars (`timelineBars`, `horizontalBars`, `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars`): `(0.40, 0.06)` baseline scale (`scaleY`/`scaleX`) + late-faded value/total labels and backdrops (holding stacked totals/separators until the final series under `order: "series"`).
    - `varianceBridge`: `(0.45, 0.08)` staggered bridge steps with progressive connector stroke reveal followed by baseline bar growth and late-faded labels.
    - `multiScenarioLines`: `(0.55, 0.10)` arc-length `StrokeReveal` with `AlongStroke` markers and late-faded leaders/labels/backdrops.
    - `stackedArea`: `(0.60, 0.00)` synchronized plot-box left-to-right wipe across all series (including leading-zero series) + late-faded leaders/labels/backdrops.
    - `footballField`: `(0.40, 0.07)` center `scaleX` range bars, delayed uniform midpoint diamond pop-in, and late-faded labels/backdrops.
    - `scatter`, `bubble`: `(0.35, 0.08)` leaf-centered scale + fade on `marker` (`scatter`) or `shape` (`bubble`) + late-faded labels/backdrops.
    - `pie`, `donut`: `(0.35, 0.06)` center-scaled slices, delayed outside leader `StrokeReveal`, late-faded slice labels, and trailing `donutCenter` pop-in when present.
    - `treemap`, `groupedTreemap`: `(0.35, 0.05)` squarified visual `layoutOrder` reveal (`0.85 -> 1.0` center scale + fade on tiles; opacity-only fade on `treemapGroup` cards; `target.treemapGroup` expands into group + visual-order tiles).
    - `sankey`: `(0.30, 0.25)` sequential stage-by-stage `scaleY` + fade (gating shape, leader, backdrop, label) interleaved with eased left-to-right link wipes across `[stageEnd(src), stageStart(dst)]` (including skip-stage links); standalone `sankeyStage`/`sankeyNode`/`sankeyLink` sub-targets animate over `durationSec`. On `target.sankeyPath`, each unentered hop `h` runs over `[targetStart_k + h * itemDur_k, targetStart_k + (h + 1) * itemDur_k]` decoupled from `staggerSec`, so `targets: [pathA, pathB]` with `staggerSec: 0` fans out concurrently without collapsing link wipes to `0s`.
  - Auto-late-fade overlay marks: Whole-chart `revealChart` automatically hides and late-fades any unowned `mark` overlays over each chart's own `[max(targetStart_k, targetEnd_k - 0.4 * itemDur_k), targetEnd_k]` without extending `maxEndSec`. Marks given an explicit entrance (`draw(target.mark(...))`, `reveal(target.mark(...))`, or `reveal(target.chartRole(id, "mark"))`) yield cleanly without `DUPLICATE_ENTRANCE`. Sub-target `revealChart` never auto-owns marks.
- `draw`: Polymorphic arc-length stroke reveal (`staggerSec?` default `0.1`, `delaySec?`, `durationSec?` default `0.55`) across rules, charts, diagrams, and SVGs, advancing a sequential stagger slot across `targets[]` (preserving per-item preset/mark/label metadata):
  - **Rules, charts & diagrams:** Targets `rule` nodes, `multiScenarioLines` charts or series (`part` omitted or `"stroke"`), stroke marks (`referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay`; `part` omitted or `"stroke"`), `callout` marks (`part` omitted or `"leader"`), and `diagram` nodes or connectors (`diagramConnector`, `diagramBusBranch`). Applies `LateFade` arrowheads, `AlongStroke` line markers, `Sequential` strokes, `PerSubpath` bus fan-out, immediate `callout` markers with late-faded backdrop/label, and auto-faded diagram connector labels unless explicitly owned.
  - **SVG `node` & `svgElement`:** Targets a named SVG `image` node or `target.svgElement(id, elementId)` with optional `fillMode?: "traceThenFill" | "fade"` (default `"traceThenFill"`) and `order?: "sequential" | "parallel"` (default `"sequential"`). Rejects raster `image` nodes and requires every element in `targets[]` to be an SVG target whenever `fillMode` or `order` is set (`INCOMPATIBLE_ACTION_TARGET`). `"traceThenFill"` traces stroked paths and visible fill-only shapes or flattened text (skipping soft radial-gradient 0%-opacity glow halos) before cross-fading fills; `"fade"` traces authored strokes only and fades fill-only shapes and embedded images.

### Attention (2)

- `highlight`: Supports **sub-target peer dimming**, **page-level spotlight dimming**, multi-target `targets[]`, and fractional intra-beat sequencing (`dimOpacity?` default `0.25`, `until?`, `untilAt?`, `at?`, `delaySec?`; fixed `0.2s` ramp-in and storyboard `defaults.releaseDurationSec`):
  - **Sub-target peer dimming:** Pass `target` or non-empty `targets[]` pointing to `chart` sub-targets or `target.sankeyPath(id, nodes)` (preserving crisp `chrome`; within one `highlight`, distinct `sankeyPath`s or path + member selectors union-deduplicate shared nodes/links cleanly, while duplicate identical/label-aliased selectors or overlapping same-beat `highlight`s sharing any expanded node/link emit `CONFLICTING_ACTION`), `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell` (unified with row dimming; body-cell highlights keep table headers crisp at `1.0`; preserve column-`0` row labels via `targets: [col0Cell, valueCell]`), `listItem`, `diagramAnchor` (independent anchor pool keeping non-anchored lane headers crisp at `1.0`, with top-down nested-anchor visibility so highlighting a child keeps its enclosing parent anchors at `1.0`), `diagramConnector`, or `diagramBusBranch` to dim peer siblings to `dimOpacity`.
  - **Page-level spotlight dimming:** Pass `target: target.node(id)`, `target: target.span(id)`, `target: target.svgElement(id, elementId)`, `targets` mixing `node`, `span`, and/or `svgElement` selectors (each requiring positive layout area or non-empty span `rects`), or explicit `rect: { x, y, width, height }` (finite positive dimensions), with optional `padding?` (default `4` on blocks/`svgElement`, `1.5` on `span`, finite `>= 0`) and `radius?` (default `4` on blocks/`svgElement`, `2` on `span`, finite `>= 0`). Paints a unified pooled-mask `Page.fill` wash (pre-blended over `#FFFFFF`, camera-mapped for `LinearGradient`, and single-path composited across multi-line span rects so overlapping lines never double-weight) in Pass 1 camera space below `emphasisBox` overlays so spotlighted regions stay at `100%` brightness while surrounding page content dims to `dimOpacity` on both light and dark themes.
  - **Fractional intra-beat timing:** Use `at` (`[0, 1)`) and optional `untilAt` (`(0, 1]`, `at < untilAt`) anchored strictly to resolved `speechDurationSec` so sequential `A -> B -> C` handoffs stay synced across `--estimate` and TTS providers (rejects `speechDurationSec === 0` with `INVALID_BEAT_TIMING`). Never combine `at` or `untilAt` with `delaySec`, or `untilAt` with `until` (`INVALID_VALUE`).
  - **Validation & composition:** Pass exactly one of `target`, non-empty `targets`, or `rect` (throws `F10Error("INVALID_VALUE")` in builders; `INCOMPATIBLE_ACTION_TARGET` in raw specs); `padding`/`radius` require `rect` or all `node`/`span`/`svgElement` selectors; `chartRole`, `diagramConnectorLabel`, zero-area nodes or `svgElement` rects, and empty-rect spans emit `INCOMPATIBLE_ACTION_TARGET`. Same-beat `CONFLICTING_ACTION` is window-overlap-aware, allowing disjoint fractional windows (`A -> B -> A`) while rejecting overlapping duplicates. Page-level spotlights compose cleanly with `zoom`, sub-target `highlight`, and `emphasisBox` in the same beat.
- `emphasisBox`: Draws an active post-page visual cue above any page-level spotlight wash (`style?: "box" | "underline" | "wash"` default `"box"`, `strokeColor?`, `strokeWidth?` default `2.0`, `fillColor?`, `fillBlend?: "auto" | "multiply" | "screen" | "sourceOver"` default `"auto"`, `padding?` default `4` on blocks / `1.5` on `span` [`1.0` for `span` `underline`], `radius?` default `4` on blocks / `2.0` on `span`, `durationSec?` default `0.35`, `until?`, `untilAt?`, `at?`, `delaySec?`).
  - **Styles & ink-preserving blend:** `"box"` draws a rounded-rect border progressively clockwise (defaulting `strokeColor` to `defaults.emphasisColor` and allowing optional `fillColor`); `"underline"` draws left-to-right along the bottom edge (rejecting `fillColor`); `"wash"` sweeps a translucent highlighter fill left-to-right (defaulting `fillColor` to `defaults.emphasisWashColor` `"#F5C54259"` and rejecting `strokeColor`). `fillBlend: "auto"` resolves `Multiply` on light pages (`L >= 0.5`) and `Screen` on dark pages (`L < 0.5`) from `Page.fill` WCAG luminance to preserve text contrast and opaque alpha across release fades. Multi-line `target.span(id)` fills composite through one pooled mask to eliminate overlap seams, while `underline` and `box` strokes reveal sequentially across wrapped lines.
  - **Kinematics & targeting:** Progressively draws in over `durationSec` (`easeOutCubic`) and dissolves via opacity over `defaults.releaseDurationSec` on release. Pass exactly one of `target` (any target resolving to a positive-area bbox or non-empty `span` rects, including `node`, `span`, `svgElement`, `tableCell`, and `diagramAnchor`) or explicit `rect`; supports fractional `at`/`untilAt` under the same rules as `highlight`.

### Camera (1)

- `zoom`: Smoothly frames one target, a multi-target union rect, or an explicit slide region in vector camera space (`target?`, non-empty `targets?`, or explicit in-page `rect?`, mutually exclusive; `paddingPt?` default `24` [set `0` for exact framing], `maxZoom?` default `3.5` in `(1, 64]`, `until?: "nextBeat" | "sceneEnd"` default `"nextBeat"`, `untilAt?` in `(0, 1]`, `at?` in `[0, 1)`, `delaySec?` default `0`, `durationSec?` default `0.6`, finite `>= 0`; releases over storyboard `defaults.releaseDurationSec` `0.25s`). Set `durationSec: 0` on beat 0 (`delaySec: 0` or `at: 0`) to pre-frame an incoming `slide`/`fade` transition (`toState`) at the target pose with zero pillarbox flash, or later in a scene for a clean hard camera cut (including short final beats where release begins immediately at `tStart`).
  - Target rules: Accept `node`, `span` (framing the union bbox of its per-line `rects`), `svgElement`, `diagramAnchor`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, or `diagramConnectorLabel` targets with positive page-space area (with `targets[]` framing their tight axis-aligned union rect) or explicit in-page `rect` (`x >= 0`, `y >= 0`, within page bounds). Chart sub-targets, `chartRole`, `diagramConnector`, `diagramBusBranch`, empty `targets[]`, zero-area targets, empty-rect spans, and out-of-page rects emit `INCOMPATIBLE_ACTION_TARGET`.
  - Fractional timing & conflicts: Supports `at` (`[0, 1)`) and `untilAt` (`(0, 1]`, `at < untilAt`) anchored strictly to resolved `speechDurationSec` under the same rules as `highlight` and `emphasisBox` (rejects `speechDurationSec === 0` with `INVALID_BEAT_TIMING`; never combine `at` or `untilAt` with `delaySec`, or `untilAt` with `until`). Same-beat `CONFLICTING_ACTION` is window-overlap-aware on the single camera track: disjoint fractional windows (e.g., `at: 0, untilAt: 0.35` -> `at: 0.35, untilAt: 0.68` -> `at: 0.68, until: "nextBeat"`) are valid regardless of array order, while overlapping fractional windows, omitted `untilAt` before a later `at`, or any beat containing `delaySec` alongside another `zoom` emit `CONFLICTING_ACTION`.
  - Framing & composition: Uses canvas-aspect viewport framing so zoomed portrait pages expand edge-to-edge across widescreen (`16:9`) canvases while settled resting/mid-zoom frames stay centered/in-page and clip cleanly to the expanding MediaBox; interpolates via reciprocal-zoom optical dolly (`(viewX, viewY, logScale)` with matte-aware mid-flight viewports) so every corner zoom tracks an exact straight diagonal line on screen with zero vertical overshoot, composes cleanly with page-level `highlight` spotlights and `emphasisBox` overlays in Pass 1 camera space, and preserves static-hold deduplication.
  - Piecewise continuous choreography: Consecutive `zoom` steps—both cross-beat (`until: "nextBeat"` with `delaySec: 0`, `untilAt: 1.0` with `pauseAfter: 0` + `at: 0`, or `until: "sceneEnd"` followed by another `zoom`) and intra-beat abutting handoffs (`untilAt: f` followed by `at: f`)—pan and zoom directly `A -> B` with zero zoom-out bounce. A single `untilAt` zoom (or gapped `untilAt` < next `at`) releases smoothly back to the full-page resting view mid-beat, mid-release and mid-flight interruptions transition continuously (`C0`) from the active pose, and zooming to a full-page rect (`zoom === 1`) eases back to the resting view.

### Spotlight `until` & Zero-Flash Cross-Fades

- Set `until: "nextBeat"` (default) to release smoothly over `defaults.releaseDurationSec` (`0.25s`) at the start of the next beat, `untilAt` to release at a fraction of `speechDurationSec` inside the beat, or `until: "sceneEnd"` to hold until the scene ends.
- For consecutive `highlight` spotlights on the page pool or the same chart, table, list, or diagram, pair `until: "nextBeat"` on beat `N` with `delaySec: 0` on beat `N + 1`, or pair `untilAt: f` with `at: f` inside the same beat. Cohort-keyed solver coupling aligns incoming ramp-in to outgoing release so ambient surroundings, shared cutouts, and cross-row cell switches never flash or dip between steps.

### Cross-Page Transitions

- Transitions (`fade`, `slide`) consume the final beat's `pauseAfter`, so ensure `pauseAfter >= transitionDurationSec` (`0.6s >= 0.35s` by default; shorter pauses fail with `INVALID_TRANSITION_DURATION`).
- The final scene always resolves to `cut`. Scenes ending with `until: "sceneEnd"` `zoom`, `highlight`, or `emphasisBox` preserve those states on `fromState` across outgoing `fade` and `slide` transitions, while final-beat `until: "nextBeat"` actions (and `untilAt` releases, clamped to `transitionStartSec`) release cleanly before the transition begins.

## 5. Voice-Over, TTS Providers, Cache & Audio Mastering

### Pronunciations & `say` Escape Hatch

- Put compact visual notation in `beat.caption` and expand acronyms via storyboard-level `pronunciations` (single longest-first pass with ASCII word boundaries on word-character edges).
- When a beat needs phrasing that diverges from `pronunciations`, set `beat.say`. Setting `say` acts as a verbatim whitespace-normalized escape hatch and skips `pronunciations` expansion.

### `VoiceSpec` Providers (4)

| Provider      | Default model            | Env API key          | Notes                                                                                           |
| :------------ | :----------------------- | :------------------- | :---------------------------------------------------------------------------------------------- |
| `gemini`      | `gemini-3.8-flash-tts`   | `GEMINI_API_KEY`     | `voiceId` (prebuilt, `voice_...`, or `voicekey_...`), optional `speed`, `style`, `languageCode` |
| `elevenlabs`  | `eleven_multilingual_v2` | `ELEVENLABS_API_KEY` | `voiceId`, optional `speed`, `continuity`                                                       |
| `openai`      | `gpt-4o-mini-tts`        | `OPENAI_API_KEY`     | `voiceId`, optional `speed`, `baseUrl`, `instructions`                                          |
| `prerecorded` | none                     | none                 | Loads `.wav` from disk on every run                                                             |

- For `openai` with a custom `baseUrl` (default `"https://api.openai.com/v1"`), `OPENAI_API_KEY` is never auto-forwarded to loopback or plaintext `http:` hosts. Pass explicit `ttsOptions.apiKey` when a local server requires authentication.
- For `prerecorded`, resolve each beat from `beat.audioFile` (relative to `baseDir`) or `<baseDir>/<voice.baseDir ?? ".">/<beatKey>.wav`, where `beatKey` is `beat.id` or `scene-<sceneIndex>.beat-<beatIndex>`.

### Cache, Offline/Estimate Modes & Mastering

- Synthesized audio commits atomically to `.f10-cache/tts/` (override programmatically via `cacheDir`, or on CLI via `F10_TTS_CACHE_DIR` resolved from `cwd`) keyed by SHA-256 of provider, model, voice settings, spoken text, continuity text, and trim profile.
- Use `--offline` (`offline: true`) in CI to fail fast on any uncached beat (`TTS_CACHE_MISS`) with zero network requests.
- Use `--estimate` (`estimate: true`) for keyless dry runs (`150` Latin WPM / `250` CJK CPM) and silent-audio draft renders. Never combine `--offline` and `--estimate`.
- Pass `trim?: boolean` (default `true`; non-boolean throws `F10Error("INVALID_VALUE")`) on `checkVideo()` / `renderVideo()` to enable built-in breath-preserving silence trim (`-42 dBFS`, `35ms`/`50ms` pads) and capped RMS leveling (`-20 dBFS`, max `+4 dB`; opt in for `prerecorded` with `trimPrerecorded: true`).
- During `renderVideo()`, narration audio assembles to exact CFR duration and masters stereo 48 kHz WAV via FFmpeg pan-before-2-pass `loudnorm` to `-16 LUFS` (`-1.5 dBTP`, `11 LU`). Silent or `--estimate` runs without music emit exact-length silent stereo (`normalizationType: "silent"`).
- When `storyboard.music` is set, FFmpeg decodes any supported audio stream (`.wav`/`.mp3`/`.flac`/`.m4a`, ignoring embedded album art), slices `startOffsetSec`, loops with a clickless `50ms` raised-cosine crossfade (or trims cleanly when `loop: false`), levels voice and music buses independently to `-16 LUFS`, applies pure-TS gap-merged speech-window ducking (`duckHoldSec` merges short inter-beat pauses to prevent pumping, while silent timed beats such as voiceless intros/outros stay at full `volumeDb`) and raised-cosine fades, and enforces `-1.5 dBTP` via a 4x-oversampled FFmpeg `alimiter` with `0.000 ms` duration drift. Under `--estimate` or voiceless timelines, active music renders unducked at `~ targetLufs + volumeDb` (`-22 LUFS` by default) rather than boosting to `-16 LUFS`.

## 6. Sidecar Captions (`.srt` / `.vtt`)

- Captions are sidecar-only: `beat.caption` is the single text source for both TTS narration (expanded via `pronunciations`) and `.srt`/`.vtt` sidecar cues, keeping slide geometry free of burned-in caption gutters so one document compiles cleanly to PDF, PPTX, PNG, and MP4.
- Every beat with non-empty `beat.caption` emits a timed `CaptionCue`; omitting `beat.caption` (optionally setting `beat.say` for voice-only narration) emits no subtitle cue cleanly.
- Format sidecars programmatically via `formatSrt(cues: readonly CaptionCue[], options?)` and `formatVtt(cues: readonly CaptionCue[], options?)` (consuming `checkResult.captionCues`; rejects non-array input with `F10Error("INVALID_VALUE")`; default `maxCharsPerLine: 42`, minimum `10`, Latin/CJK display-width wrapping, monotonic millisecond clamping, VTT `&`/`<`/`>` escaping), or write them atomically via `srtPath`/`vttPath` (`--srt`/`--vtt` on `f10 video render`).

## 7. Audit & Render Workflow, Diagnostics & Errors

### Node API & CLI Workflow

1. Audit spatial layout, audio or estimates, and CFR timeline without FFmpeg:
   - Programmatic: `await checkVideo(documentOrCompiled, storyboard, options?)` accepts `DocumentInput | CompiledDocument` (reuses a caller-owned `CompiledDocument` without disposing it, rejecting `fonts`/`images` options in that case; hydrates `BuiltDocument.assets`, `BuiltDocument.fonts`, and `BuiltDocument.bundledLatin` relative to `options.baseDir ?? process.cwd()`, rejecting `options.fonts` conflict with `F10Error("INVALID_VALUE")`). Validates `storyboard.music` readability FFmpeg-free before TTS (`AUDIO_FILE_NOT_FOUND`) and reports resolved `musicPath`. Resolves canvas dimensions from `storyboard.video` or, when omitted, from the first referenced scene's page aspect ratio (`1080px` short edge @ `30fps`). Populates `captionCues?: readonly CaptionCue[]` directly consumable by `formatSrt()` / `formatVtt()`, and formats reports via `formatVideoAuditText(result.videoReport)`.
   - CLI: `f10 video check <slides> <storyboard> [-f text|json] [--estimate | --offline] [--font <path>...]`. Accepts `-` stdin on at most one input; composes repeatable `--font <path>` (file or dir, resolved from `cwd`) additively after `BuiltDocument.fonts` / `BuiltDocument.bundledLatin`; honors `F10_TTS_CACHE_DIR` (resolved from `cwd`; default `<storyboardBaseDir>/.f10-cache/tts`).
   - Resolve every spatial and temporal hard error until `result.hasErrors === false` (exit `0`).
2. Render portable BT.709 H.264/AAC CFR `.mp4` (`+faststart`) and optional atomic `.srt`/`.vtt` sidecars:
   - Programmatic: `await renderVideo(documentInput, storyboard, options)` requires a raw `DocumentSpec` or `BuiltDocument` (hydrating `BuiltDocument.assets`, `BuiltDocument.fonts`, and `BuiltDocument.bundledLatin` and mirroring fonts across workers via `snapshotFontSet`; rejects `CompiledDocument` or `BuiltDocument.fonts`/`bundledLatin` + `options.fonts` with `F10Error("INVALID_VALUE")`) so worker threads (`workers` default `4`, `maxInFlight` default `8`) reconstruct identical compiled documents. Runs a single-pass pre-TTS static storyboard and music-file gate before audio resolution, throwing `VideoError("VIDEO_RENDER_BLOCKED")` with zero TTS or FFmpeg calls on spatial or static storyboard errors.
   - CLI: `f10 video render <slides> <storyboard> -o <path> [--draft] [--estimate | --offline] [--srt <path>] [--vtt <path>] [--font <path>...]`. Rejects `-` on `-o`, `--srt`, and `--vtt`; resolves FFmpeg via `F10_FFMPEG_PATH` or `"ffmpeg"` and TTS cache via `F10_TTS_CACHE_DIR`; writes plain-text status to `stdout` and concise TTY-aware throttled progress (`200ms` TTY / `2000ms` non-TTY) to `stderr`.
   - Draft previews (`--draft` / `quality: "draft"`): Automatically downscales any valid `storyboard.video` (or derives from page aspect ratio when `storyboard.video` is omitted) to aspect-preserved `<= 720px` short edge and `<= 15fps` while switching FFmpeg to ultrafast CRF 23; semantically invalid `storyboard.video` passes through unrounded so `INVALID_VIDEO_CONFIG` blocks render before TTS.
   - Final render: Omit `--draft` or use `quality: "final"` once pacing and sidecar cues pass review.

### 18 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (12, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`.
- **Advisory warnings (6, non-blocking, CLI exit `0`):**
  - Targets: `UNREFERENCED_TARGET` (opt-in via `thresholds: { warnUnreferencedTargets: true }`; `report.unreferencedTargets` is always populated).
  - Pacing & timing: `HIGH_SPEECH_PACE` (default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`.

### 12 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional own context properties (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`, `workerId`, `checkResult`), keeping core `ERROR_CODES` (`47`) separate (`references/diagnostics-and-cli.md`):

- Audio & TTS (exit `2`): `INVALID_WAV`, `TTS_AUTH_MISSING`, `TTS_REQUEST_FAILED`, `TTS_TIMEOUT`, `TTS_INVALID_RESPONSE`, `AUDIO_FILE_NOT_FOUND`.
- Cache (exit `2`): `TTS_CACHE_MISS`, `TTS_CACHE_CORRUPT`.
- FFmpeg & worker pool (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`.
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches the pre-flight `checkResult`).
