# Structured Video and Storyboards Reference

Author audio-driven narrated MP4 videos and `.srt`/`.vtt` sidecars from `f10` documents using `"f10-engine/video"` and the `f10 video` CLI. Inspect full TypeScript signatures in `node_modules/f10-engine/dist/video/*.d.ts` and `dist/node/video/*.d.ts`.

## 1. Entrypoints & Slide-to-Storyboard Join

`DocumentSpec` defines fixed-page layout and `StoryboardSpec` defines declarative timing and motion without hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically, and captions are sidecar-only (no burned-in caption gutters).

### Package Entrypoints (`"f10-engine/video"`)

- **Browser bundle (`"browser"` export condition):** Exposes `storyboard`, `scene`, `beat`, `target`, `VIDEO_PRESETS`, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, `isVideoAuditDiagnosticCode`, `formatVideoAuditText`, `formatSrt`, and `formatVtt` with zero `node:*`, DOM, FFmpeg, or WASM dependencies on import.
- **Node bundle (`"node"` and `"default"` export conditions, Node `>=22.18.0`):** Re-exports all browser values plus `checkVideo`, `renderVideo`, `VIDEO_ERROR_CODES`, `VideoError`, `isVideoError`, and `isVideoErrorCode` without eagerly loading WASM on import. Non-Node runtimes must resolve the `"browser"` export condition to avoid Node imports.

### Slide-to-Storyboard Join Contract

- Assign a unique `PageSpec.id` to every animated page and match each `scene.pageId` to that ID (`UNKNOWN_PAGE_ID` if missing).
- Attach page-unique `NodeSpec.id` and inline `span({ id })` values (`references/primitives-and-layout.md`) to targetable elements. Adding `id` values does not alter PDF or PPTX output bytes.
- Unused named nodes on referenced pages populate `videoReport.unreferencedTargets`; advisory `UNREFERENCED_TARGET` stays off unless `thresholds: { warnUnreferencedTargets: true }` is set.
  - Non-final `morph` transitions count auto-matched IDs, explicit `pairs` endpoints, and valid `exclude` IDs as referenced; preempted shared IDs on the unpaired side remain unreferenced unless targeted elsewhere (see `### Morph Transitions`).
- When targeting a `chart()` or `image()` leaf by `id`, pass leaf options only (`{ id, fit?, label? }`, without `BoxWrapperOptions`) and wrap externally (`box({ height }, chart(spec, { id }))`), because adding `BoxWrapperOptions` moves `id` onto the outer `box` and hides leaf sub-targets (`references/primitives-and-layout.md` Section 1).

## 2. Storyboard DSL, Canvas & Defaults

Builders `storyboard(input)`, `scene(input)`, and `beat(input)` validate plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` and returning deep-frozen specs.

- **Scene & beat fields:**
  - `scene` accepts `{ id?, pageId, transition?, beats }`; `beat` accepts `{ id?, caption?, audioFile?, durationSec?, pauseAfter?, actions? }`. `audioFile` and `durationSec` are mutually exclusive (`F10Error("INVALID_VALUE")` upfront in both `beat()` and raw specs).
  - `SceneTransitionInput` accepts `"cut"`, `"fade"`, `"morph"`, `{ type: "cut" }`, `{ type: "fade", durationSec? }`, `{ type: "slide", direction: "left" | "right" | "up" | "down", durationSec? }`, or `{ type: "morph", durationSec?, exclude?, pairs? }`.
- **Beat timing & `activeDurationSec`:** Each beat's active window (`activeDurationSec`) comes from either its local `.wav` duration (`beat.audioFile`, resolved relative to `baseDir`) or explicit `beat.durationSec` (silent/music-backed beats). A pure pause beat (no `audioFile`, no `durationSec`, no non-empty `caption`, `pauseAfter > 0`) resolves to `activeDurationSec: 0`; a beat with non-empty `caption` lacking both `audioFile` and `durationSec` emits `MISSING_BEAT_DURATION`. Total beat duration (`activeDurationSec + pauseAfterSec`) must be `> 0` (`INVALID_BEAT_TIMING`).
- **Duplicate `beat.id` & `beatKey`:** Duplicate `beat.id` and implicit-vs-explicit computed `beatKey` collisions (`scene-<si>.beat-<bi>`) throw `F10Error("INVALID_VALUE")` in `storyboard()` and emit `INVALID_BEAT_TIMING` on raw unbuilt specs in `checkVideo()` and `renderVideo()` before external audio I/O.
- **Whole-video budget:** Optional `targetDurationSec` emits advisory `DURATION_BUDGET_EXCEEDED` when total duration exceeds it.

### `StoryboardDefaultsSpec` Defaults

| Field                   | Default                                  |
| :---------------------- | :--------------------------------------- |
| `beatPauseSec`          | `0.35`                                   |
| `sceneEndPauseSec`      | `0.6`                                    |
| `transitionDurationSec` | `0.35` (`fade`/`slide`), `0.6` (`morph`) |
| `dimOpacity`            | `0.25`                                   |
| `releaseDurationSec`    | `0.25`                                   |
| `emphasisColor`         | `"#0F766E"`                              |
| `emphasisWashColor`     | `"#F5C54259"`                            |

### Canvas Resolution, Page-Aspect Default & `VIDEO_PRESETS`

- **`StoryboardInput.video` vs `StoryboardSpec.video`:** `storyboard()` accepts a `VIDEO_PRESETS` key or `{ widthPx, heightPx, fps }` (`VideoConfig`) and canonicalizes it to `VideoConfig` on `StoryboardSpec.video`.
- **Domain bounds:** Even `widthPx`/`heightPx` in `[2, 16384]`, frame bytes `<= 256 MiB`, and integer `fps` in `[1, 120]` (`INVALID_VIDEO_CONFIG` otherwise).
- **Omitted `storyboard.video`:** Derives canvas dimensions from the first referenced scene's page aspect ratio at `1080px` short edge @ `30fps` for final (`720px` @ `15fps` for draft), rounded to positive even integers and clamped to `16_384px` / `256 MiB` (e.g., `960x540pt -> 1920x1080`, Letter -> `1080x1398`).
- **Draft downscaling (`quality: "draft"` / `--draft`):** Automatically downscales any valid `storyboard.video` to aspect-preserved `<= 720px` short edge and `<= 15fps`. Invalid dimensions pass through unchanged so `INVALID_VIDEO_CONFIG` blocks before external audio I/O.

| Preset          | Resolution  | FPS  |
| :-------------- | :---------- | :--- |
| `1080p`         | `1920x1080` | `30` |
| `vertical1080p` | `1080x1920` | `30` |
| `square1080p`   | `1080x1080` | `30` |
| `portrait4x5`   | `1080x1350` | `30` |

### Background Music (`StoryboardMusicSpec`)

Configured solely in `StoryboardSpec.music` (no CLI override). `file` resolves relative to `baseDir`; `startOffsetSec` at or beyond the decoded track duration throws `F10Error("INVALID_VALUE")` during `renderVideo()`.

| Field            | Default | Range / rule             |
| :--------------- | :------ | :----------------------- |
| `volumeDb`       | `-6`    | `[-60, 12]`              |
| `duckDb`         | `-8`    | `[-48, 0]` (`0` = off)   |
| `fadeInSec`      | `0.5`   | `>= 0`                   |
| `fadeOutSec`     | `1.5`   | `>= 0`                   |
| `loop`           | `true`  | boolean (`false` trims)  |
| `startOffsetSec` | `0`     | `>= 0`, `< audio length` |
| `duckAttackSec`  | `0.25`  | `>= 0`                   |
| `duckReleaseSec` | `0.6`   | `>= 0`                   |
| `duckHoldSec`    | `1.0`   | `>= 0`                   |

```ts
import { beat, scene, storyboard, target } from "f10-engine/video";

export default storyboard({
  targetDurationSec: 30,
  scenes: [
    scene({
      pageId: "revenue",
      transition: { type: "slide", direction: "left" },
      beats: [
        beat({
          id: "rev-grow",
          caption: "FY26E ARR rises 28% YoY to $420M.",
          audioFile: "audio/rev-grow.wav",
          actions: [{ effect: "revealChart", target: target.node("rev-chart") }],
        }),
        beat({
          id: "rev-focus",
          caption: "FY26E adds $92M on enterprise deals.",
          audioFile: "audio/rev-focus.wav",
          actions: [
            { effect: "zoom", target: target.node("rev-card"), until: "sceneEnd" },
            {
              effect: "highlight",
              target: target.node("rev-card"),
              dimOpacity: 0.3,
              until: "sceneEnd",
            },
            { effect: "draw", target: target.mark("rev-chart", { kind: "growthArrow", index: 0 }) },
            { effect: "highlight", target: target.bar("rev-chart", "FY26E"), until: "sceneEnd" },
          ],
        }),
      ],
    }),
  ],
});
```

## 3. Typed Target Selectors (`target` Namespace, 30 Methods)

Optionally inspect `compiled.targets()` (`references/diagnostics-and-cli.md`) when resolved page IDs, node IDs, span IDs, SVG element IDs, labels, or indices are not already known from the authored spec.

- **Top-level, SVG & Sankey path (5):** `target.node(id)`, `target.span(id)`, `target.svgElement(id, elementId)`, `target.chartRole(id, role)`, `target.sankeyPath(id, nodes)`.
- **Chart sub-targets (16, all accept optional trailing `part?: ChartPart`):**
  - Single-key `(id, key, part?)`: `target.bar`, `target.stackCategory`, `target.bridgeStep`, `target.series`, `target.range`, `target.slice`, `target.donutCenter(id, part?)`, `target.treemapGroup`, `target.sankeyStage`, `target.sankeyNode`, `target.mark`.
  - Object-key `(id, selector, part?)`: `target.groupedBar(id, { category, series }, part?)`, `target.stackedSegment(id, { category, series }, part?)`, `target.xyPoint(id, { series, point }, part?)`, `target.tile(id, item | { group?, item }, part?)`, `target.sankeyLink(id, { sourceId, targetId }, part?)`.
- **Tables, lists & diagrams (9):** `target.tableHeaderRow(id, row)`, `target.tableBodyRow(id, row)`, `target.tableColumn(id, column)`, `target.tableCell(id, { row, column, section? })`, `target.listItem(id, item)`, `target.diagramAnchor(id, anchor)`, `target.diagramConnector(id, connector)`, `target.diagramBusBranch(id, connector, branch)`, `target.diagramConnectorLabel(id, { connector, branch?, label })`.

### Selector Resolution Rules

- **`IndexOrName`:** 0-based integers select positionally (`UNKNOWN_TARGET` if out of range); strings match exact case-sensitive labels (`UNKNOWN_TARGET` on 0 matches, `AMBIGUOUS_TARGET` on 2+).
- **`target.span(id)`:** Valid on `emphasisBox`, page-level `highlight`, and `zoom`. Rejected on all entrance actions and empty-rect spans (`INCOMPATIBLE_ACTION_TARGET`).
- **`target.svgElement(id, elementId)`:**
  - Matches uniquely named `<g>`, `<path>`, basic shapes (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, reported as `kind: "path"`), `<text>`, or `<image>` inside a named SVG `image` node.
  - Excludes `<defs>`, `<clipPath>`, `<mask>`, and `<pattern>` descendants. Missing IDs or raster/non-image nodes emit `UNKNOWN_TARGET`; duplicate IDs emit `AMBIGUOUS_TARGET`.
- **`target.sankeyNode(id, node, part?)`:** In TS builders, a bare string lowers to `{ nodeId }`; raw JSON requires canonical `{ nodeId } | { label }`.
- **`target.sankeyPath(id, nodes)`:** Requires `>= 2` consecutive forward-linked Sankey nodes (`< 2` throws `F10Error("INVALID_VALUE")`; bare strings lower to `{ nodeId }`, raw JSON requires `{ nodeId } | { label }`). Missing/reversed/self links or non-Sankey charts emit `UNKNOWN_TARGET`; duplicate labels emit `AMBIGUOUS_TARGET`; supports `revealChart`, `reveal`, `highlight`, and `zoom` (`INCOMPATIBLE_ACTION_TARGET` elsewhere).
- **`target.tableCell`:** `section` defaults to `"body"`. Columns covered by `colSpan > 1` canonicalize to the owning cell's `colStart`.
- **`groupedTreemap` `target.tile`:** Pass `{ group, item }` for numeric indices (numeric `item` without `group`, unmatched labels, or specifying `group` on ungrouped `treemap` emit `UNKNOWN_TARGET`); omit `group` only when the string `item` label is unique across all groups (duplicate labels emit `AMBIGUOUS_TARGET`).
- **Diagram sub-selectors:** `DiagramConnectorSelector` accepts a 0-based index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `DiagramLabelSelector` accepts a 0-based index or `{ elementId }`.

## 4. Motion Vocabulary (7 Actions) & Transitions

### Shared Visibility, Exclusivity & Timing Rules

- **Scene-entry visibility:** Targets owned by any entrance start hidden at scene entry until their entrance begins; untargeted nodes stay visible from frame 0.
- **Single-entrance ownership:** Overlapping entrances on the same scene (whole-SVG `node` with `svgElement`, ancestor with descendant `svgElement`, or overlapping entries in `targets[]`) emit `DUPLICATE_ENTRANCE`.
- **`sankeyPath` DAG-frontier rule:** On `sankeyPath` entrances (`revealChart`/`reveal`) in beat `b`, links keep single-entrance ownership, while any whole `sankeyNode` (`part` omitted) entered in beat `< b` skips without delay.
  - Same-beat node reuse, partial-`part` overlap, direct `sankeyNode`/`sankeyStage` re-entry, or zero unentered items emit `DUPLICATE_ENTRANCE`.
- **Target exclusivity:** Passing `0` or `2+` of `target`, `targets`, or `rect` throws `F10Error("INVALID_VALUE")` for both built and raw specs. Empty `targets: []` is accepted by builders and emits `INCOMPATIBLE_ACTION_TARGET` in the resolver for both built and raw specs.
- **`until` & release:** On `highlight`, `emphasisBox`, and `zoom`, `until: "nextBeat"` (default) releases over `defaults.releaseDurationSec` (`0.25s`) at the next beat start; `until: "sceneEnd"` holds until scene end.
- **Fractional `at` / `untilAt`:** Supported on `highlight`, `emphasisBox`, and `zoom` (`at` in `[0, 1)`, `untilAt` in `(0, 1]`, `at < untilAt`), anchored to active beat duration (`beat.audioFile` WAV length or explicit `beat.durationSec > 0`).
  - Rejects `0s` active duration (`INVALID_BEAT_TIMING`) and forbids combining `at`/`untilAt` with `delaySec`, or `untilAt` with `until` (`INVALID_VALUE`).
- **Conflicts & advisory timing warnings:** Same-beat `CONFLICTING_ACTION` is window-overlap-aware, allowing disjoint fractional windows (`A -> B -> A`). Attention starting before its target's entrance emits advisory `ATTENTION_BEFORE_ENTRANCE`; actions running past beat end or transition start emit advisory `ACTION_EXCEEDS_BEAT`.

### Entrances (4)

All 4 entrance actions accept mutually exclusive `target` or `targets[]` (`{ effect, targets: [X], ...opts }` behaves identically to `{ effect, target: X, ...opts }`):

- **`reveal`:** Fades and translates any node, sub-target, `svgElement`, or `sankeyPath` (rejects `span`). Defaults to `from: "up"` (`12pt` travel when `from !== "none"`), `durationSec: 0.45`, and `staggerSec: 0` (parallel unless `> 0`). On `sankeyPath`, animates all unentered members together as one unit.
- **`revealRows`:** Staggers `table`/`list` nodes, table rows, or `listItem` targets (`includeHeader: false`, `staggerSec: 0.06`, `durationSec: 0.35`, `8pt` travel, flat DFS order on `list`), advancing one stagger slot across `targets[]`.
- **`revealChart`:** Animates chart `node`, any of the 15 data sub-targets (with `part` omitted), or `sankeyPath`, keeping `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0; rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes (`INCOMPATIBLE_ACTION_TARGET`).
  - `order?: RevealChartOrder` (`"category" | "series"`): Valid only on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (every element in `targets[]` must qualify; `INCOMPATIBLE_ACTION_TARGET` otherwise).
  - Multi-target `targets[]`: When `staggerSec` and `durationSec` are omitted, inter-target starts offset by the first target's preset stagger while each target retains its own preset `durationSec`/`staggerSec` defaults and auto-mark late-fade window.
  - Explicit `staggerSec` (`0` runs targets concurrently) overrides both inter-target start offsets across all targets (including `sankeyPath`) and internal item stagger on non-`sankeyPath` targets, while `sankeyPath` hops ignore `staggerSec`. Explicit `durationSec` overrides item duration across every target (including per-hop `sankeyPath` duration) without changing inter-target start offsets. Use separate `revealChart` actions with `delaySec` to decouple inter-chart offsets from internal item stagger.
  - Auto-mark late-fade: Whole-chart `revealChart` hides and late-fades unowned `mark` overlays in the final 40% of its last item duration without extending beat length; marks with explicit entrances (`draw`/`reveal`) yield without `DUPLICATE_ENTRANCE`. Sub-target `revealChart` never owns marks.
  - `sankeyPath` hop cadence: Each unentered hop runs sequentially over `durationSec`, decoupled from `staggerSec`, so `targets: [pathA, pathB]` with `staggerSec: 0` fans out concurrently without collapsing link wipes to `0s`.
  - Per-preset defaults `(durationSec, staggerSec)` and choreography:
    - `timelineBars`, `horizontalBars` `(0.40, 0.06)`: Baseline scale + lollipop dot pop-in (`ChartPart::Marker` over `0.35..1.0`, no-op on `"bar"` style) + late-faded labels.
    - `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars` `(0.40, 0.06)`: Baseline scale + late-faded labels (stacked totals wait for final series).
    - `varianceBridge` `(0.45, 0.08)`: Connector stroke reveal, then baseline bar growth + late-faded labels.
    - `multiScenarioLines`, `xyLines` `(0.55, 0.10)`: Arc-length stroke reveal with markers along stroke + late-faded labels.
    - `stackedArea` `(0.60, 0.00)`: Synchronized left-to-right plot-box wipe across all series + end labels.
    - `footballField` `(0.40, 0.07)`: Horizontal `baseline`-anchored scaling range bars (center-scaling in `"uniform"`, expanding outward from the midpoint in `"diverging"`), midpoint diamond pop-in, then late-faded labels.
    - `scatter`, `bubble` `(0.35, 0.08)`: Centered scale + fade on points/bubbles + late-faded labels.
    - `pie`, `donut` `(0.35, 0.06)`: Center-scaled slices, outside leaders, labels, then trailing center text.
    - `treemap`, `groupedTreemap` `(0.35, 0.05)`: Visual `layoutOrder` scale+fade tiles (`treemapGroup` fades card + tiles).
    - `sankey` `(0.30, 0.25)`: Stage-by-stage vertical scaling + fade interleaved with left-to-right link wipes.
- **`draw`:** Arc-length stroke reveal (`staggerSec: 0.1`, `durationSec: 0.55`), advancing a sequential stagger slot across `targets[]`:
  - **Rules, charts & diagrams:** Supports `rule`, `multiScenarioLines` / `xyLines` chart/series (`part` omitted or `"stroke"`), `referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay` (`part` omitted or `"stroke"`), `callout` (`part` omitted or `"leader"`), and `diagram` nodes, `diagramConnector`, or `diagramBusBranch`.
  - **Stroke choreography:** Arrowheads late-fade, line markers appear along the stroke, bus branches fan out per subpath, and diagram connector labels auto-fade unless explicitly owned.
  - **SVG `node` & `svgElement`:** Accepts `fillMode?: "traceThenFill" | "fade"` (default `"traceThenFill"`) and `order?: "sequential" | "parallel"` (default `"sequential"`).
  - Rejects raster images and requires every element in `targets[]` to be an SVG target when `fillMode` or `order` is set (`INCOMPATIBLE_ACTION_TARGET`).
  - `"traceThenFill"` traces stroked paths and visible fill shapes/text before cross-fading fills; `"fade"` traces authored strokes only and fades fill-only shapes and images.

### Attention (`highlight`, `emphasisBox`)

- **`highlight` sub-target peer dimming:** Dims sibling peers to `dimOpacity` (`0.25`) on chart sub-targets (chrome stays at `1.0`), `sankeyPath`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, `diagramAnchor`, `diagramConnector`, or `diagramBusBranch`.
  - Within one `highlight`, distinct `sankeyPath`s or path+member selectors union-deduplicate; duplicate identical/aliased entries or overlapping same-beat `highlight`s sharing expanded members emit `CONFLICTING_ACTION`.
  - Pure body `tableCell` (`section: "body"`) or `tableBodyRow` targets leave header dimming inactive so header rows stay at `1.0` while untargeted body cells dim; including `tableColumn`, `tableHeaderRow`, or header `tableCell` (`section: "header"`) activates header-section dimming on untargeted header cells alongside body dimming (to keep a row's label cell undimmed without dimming headers, target that body `tableCell` explicitly in `targets[]`). `diagramAnchor` keeps ancestor and descendant anchors at `1.0`.
- **`highlight` page-level spotlight:** Pass `node`, `span`, `svgElement`, mixed `targets[]` (positive area / non-empty rects), or positive `rect`.
  - Optional `padding` defaults to `4` (block/`svgElement`) or `1.5` (`span`); `radius` defaults to `4` (block/`svgElement`) or `2` (`span`).
  - Dims surrounding page regions to `dimOpacity` using the page fill below `emphasisBox`, without double-weighting multi-line `span` rects.
- **`highlight` validation:** `padding` and `radius` require `rect` or all `node`/`span`/`svgElement` selectors (`F10Error("INVALID_VALUE")` otherwise). `chartRole`, `diagramConnectorLabel`, zero-area `node`/`svgElement` targets, and empty-rect `span`s emit `INCOMPATIBLE_ACTION_TARGET`.
- **`highlight` zero-flash handoffs:** To cross-fade consecutive same-pool highlights without flashing to `1.0`, make their timing boundaries abut exactly; any gap releases toward `1.0` before re-dimming.
  - Across beats: Keeping `until: "nextBeat"` (the default) on the outgoing beat and starting the incoming highlight at `at: 0` or `delaySec: 0` couples the handoff continuously, whereas margin gaps such as `untilAt: 0.94` to `at: 0.08` release and flash.
  - Within a beat: Matching `untilAt` and the next `at` identically (for example `untilAt: 0.5` to `at: 0.5`) cross-fades cleanly without emitting `CONFLICTING_ACTION`, whereas gapped splits such as `0.48` to `0.52` release and flash.
  - Delayed handoffs into the next beat: Repeating the outgoing target at `at: 0, untilAt: X` and starting the new target at `at: X` holds focus continuously until `X` without undimming.
  - Across table targets: Rows, cells, and columns on one table share one spotlight pool, so abutting row-to-column or cell-to-column handoffs cross-fade cleanly and simultaneous `targets[]` take their union.
  - When holding focus on `until: "sceneEnd"`: Adding another same-pool `highlight` keeps the earlier target lit alongside the new one rather than replacing it; use `until: "nextBeat"` to move focus.
- **`emphasisBox`:** Draws a post-page overlay above any page spotlight on any target other than `sankeyPath` (`INCOMPATIBLE_ACTION_TARGET`), or on an explicit positive `rect` (rejects empty-rect `span` and zero-area `svgElement`).
  - Defaults: `style: "box"` (`"underline"` | `"wash"`), `strokeWidth: 2.0`, `fillBlend: "auto"` (`"multiply"` | `"screen"` | `"sourceOver"`), and `durationSec: 0.35`.
  - Padding/radius defaults: `padding` is `4` on blocks, `1.5` on `span`, or `1.0` on `span` `"underline"`; `radius` is `4` on blocks or `2.0` on `span`.
  - `"box"` and `"underline"` default `strokeColor` to `defaults.emphasisColor` (`"box"` accepts optional `fillColor`; `"underline"` rejects `fillColor`). `"wash"` defaults `fillColor` to `defaults.emphasisWashColor` and rejects `strokeColor` and `strokeWidth` (`INVALID_VALUE`).
  - `fillBlend: "auto"` resolves `"multiply"` on light pages and `"screen"` on dark pages; `"underline"` and `"wash"` sweep RTL on RTL spans. Multi-line `span` fills composite without overlap seams, while `underline`/`box` strokes reveal sequentially across wrapped lines.

### Camera (`zoom`)

- **Options & targets:** Pass mutually exclusive `target`, `targets[]` (union rect), or in-page `rect` (`x >= 0`, `y >= 0`, inside page bounds). Defaults to `paddingPt: 24` (`0` for exact framing), `maxZoom: 3.5` (range `(1, 64]`), and `durationSec: 0.6` (`>= 0`).
  - Valid targets: `node`, `span`, `svgElement`, all 16 chart sub-targets (with `part` omitted), `sankeyPath`, `diagramAnchor`, `table*`, `listItem`, and `diagramConnectorLabel` with positive area.
  - Rejected targets (`INCOMPATIBLE_ACTION_TARGET`): explicit `ChartPart`, `chartRole`, `diagramConnector`, `diagramBusBranch`, missing or zero-area target rects (including `sankeyPath`s with no positive-area members), and out-of-page rects.
- **Pre-framing & hard cuts (`durationSec: 0`):** On beat 0 (`delaySec: 0` or `at: 0`), pre-frames the incoming `slide`/`fade`/`morph` transition at the target pose (driving optical dolly interpolation on same-size `morph`); later in a scene, performs an instant camera cut (including short final beats where release starts immediately).
- **Same-beat camera conflicts:** On the single camera track, disjoint fractional windows (`at`/`untilAt`) are valid in any array order. Overlapping windows, omitted `untilAt` before a later `at`, or `delaySec` alongside another `zoom` emit `CONFLICTING_ACTION`.
- **Framing & continuity:** Framing expands to canvas aspect ratio (e.g., zoomed portrait pages fill widescreen width) and composes with `highlight` spotlights and `emphasisBox`.
  - Abutting cross-beat (`until: "nextBeat"` + `delaySec: 0`, `untilAt: 1` + `pauseAfter: 0` + `at: 0`, or `until: "sceneEnd"` -> next `zoom`) and intra-beat (`untilAt === at`) handoffs pan directly `A -> B` without bounce; gapped `untilAt` releases to full page mid-beat.

### Cross-Page Transitions

- `fade`, `slide`, and `morph` consume the final beat's `pauseAfter`; `pauseAfter < transitionDurationSec` fails with `INVALID_TRANSITION_DURATION`.
- **Duration defaults:** When `transition.durationSec` is omitted, `fade` and `slide` resolve to `defaults.transitionDurationSec ?? 0.35s`, while `morph` resolves to `defaults.transitionDurationSec ?? 0.6s` (aligned with `defaults.sceneEndPauseSec: 0.6s` so `transition: "morph"` shorthand works out of the box).
- The final scene always resolves to `cut` (so a final-scene `morph` produces zero transition frames and does not suppress `UNREFERENCED_TARGET`).
- `until: "sceneEnd"` states (`zoom`, `highlight`, `emphasisBox`) persist across outgoing `fade`/`slide`/`morph` transitions, while `until: "nextBeat"` and `untilAt` releases finish before transition start.

### Morph Transitions

`transition: "morph"` or `{ type: "morph", durationSec?, exclude?, pairs? }` animates matched actors directly in page-point space across consecutive slides, falling back to `fade` when zero painted matched nodes are active.

- **Matching precedence & `exclude`/`pairs` overrides:**
  - Steps 1–2 match 1:1 page-unique `NodeSpec.id` targets (`explicit pairs > automatic same-ID`); Step 3 runs only on matched `diagram` pairs across same-size pages to auto-pair unclaimed `box.anchor` and matched connector-label nodes (unnamed or cross-ID named).
  - `exclude?: readonly string[]` opts specific `NodeSpec.id`s out of automatic same-ID and diagram-scoped matching. Exclusion is node-only (excluding a `box` or `diagram` container does not exclude independently matched descendants, though excluding a `diagram` skips all Step 3 diagram-scoped anchor/label pairing). Each ID must be non-empty, unique, disjoint from `pairs`, and present on at least one side (`UNKNOWN_TARGET` if missing on both).
  - `pairs?: readonly { from: string; to: string }[]` pairs outgoing `from` to incoming `to`, preempting automatic same-ID matching on both endpoints without needing `exclude` (self-pairs, swaps, chains, and cycles are valid). Duplicate `from`/`to`, invalid IDs, or `exclude ∩ pairs` conflicts fail fast with `F10Error("INVALID_VALUE")`; missing endpoints emit `UNKNOWN_TARGET`; empty arrays canonicalize away.
- **Semantic chart morphing (all 18 presets & 11 marks):**
  - Cross-page chart items match by unique authored semantic key (category/label/series/`nodeId`/mark `(kind, label)`) rather than positional index; duplicate keys on either slide and unlabeled `scatter`/`bubble` points exit and enter instead of morphing.
  - Closed-contour morphing interpolates single-subpath closed shapes (`Rect`, `Circle`, `Polygon`, closed `Path`) across chart families; 2-subpath hollow donut rings cross-fade in 1:1 morphs.
  - 1-to-N split and N-to-1 merge activates between `OneLevel` (`timelineBars`, `horizontalBars`, `varianceBridge`, `treemap`, `pie`, `donut`, uniform-bar `footballField`, 1-series `scatter`/`bubble`) and `TwoLevel` (`stacked*Bars`, `grouped*Bars`, `groupedTreemap`, multi-series `scatter`/`bubble`) presets; `multiScenarioLines`, `stackedArea`, `xyLines`, `sankey`, and diverging/dumbbell `footballField` never split or merge.
  - Split/merge pairs first on unique parent group key (category, treemap group, or multi-series XY series), falling back chart-wide to series/item keys only when parent-group matching yields zero groups; hollow donut rings split into `N >= 2` annular sub-wedges and keep a hole-preserving fallback at `N == 1`.
  - Live numeric data-label ticking interpolates computed chart value labels when `prefix`, `suffix`, `separator`, `ValueFormatSpec`, and sign mode match (capping decimals at `max(decA, decB)`), silently falling back to cross-fade on incompatible formats or missing font glyphs.
- **Semantic diagram morphing:**
  - Cross-page `edge` connectors pair on unique ordered `(from.anchor, to.anchor)`, `bus` connectors on unique `from.anchor`, and `bus` branches on unique `branch.to.anchor`; duplicate connector keys exit and enter.
- **Optical dolly & silent View-Transition fallbacks:**
  - Same-size `morph` smoothly interpolates `zoom` camera poses using optical dolly interpolation (including beat-0 `durationSec: 0` pre-framing).
  - Matched actors fall back silently from page-point vector morphing to View-Transition compositing on differing page sizes, non-pure-translation endpoint scales, partial `draw`/stroke reveals, mismatched node kinds, `image` asset swaps / `fill <-> cover|contain` fit changes / active `svgElement` overrides, `chart` partial visible non-opacity overrides (pure opacity/`highlight` overrides stay vector), and `stack`/`row`/`grid`/`layer`/`list`/`table` nodes (unless elided as unpainted layout wrappers).
- **Static audit:**
  - Emits advisory `MORPH_NO_MATCHED_TARGETS` when zero effective matches remain after `pairs`/`exclude` (suppressed when `pairs` already failed `UNKNOWN_TARGET`).
  - Emits advisory `MORPH_TARGET_HIDDEN_ON_ENTRY` in `to_page` AST pre-order when the destination slide puts an entrance on a matched target, ancestor/subtree, or composite sub-targets (skipped for excluded/preempted nodes; cross-ID messages format `"fromId" -> "toId"`). Attention-only actions (`highlight`, `emphasisBox`, `zoom`) remain warning-free.

## 5. Beat Audio, External WAV Prep & Mastering

`f10-engine/video` performs zero network I/O, TTS synthesis, or disk caching. Acquire or synthesize per-beat `.wav` narration clips outside `f10` (matching the explicit asset boundary of `assetFile` and `storyboard.music`) and reference them via `beat.audioFile`, or author silent/music-backed beats with `beat.durationSec`.

- **Per-beat `.wav` loading (`beat.audioFile`):**
  - Paths resolve relative to `baseDir` (`dirname(storyboard)` in CLI, `process.cwd()` for stdin/default). Missing paths, directories, and non-regular files throw `VideoError("AUDIO_FILE_NOT_FOUND")` carrying `beatKey`.
  - Validated via pure-TS RIFF/WAVE parsing (PCM 16/24/32-bit or IEEE float32, 1 or 2 channels, `8_000..=192_000 Hz`; rejects corrupt headers, streaming sentinels, and non-finite float32 samples with `VideoError("INVALID_WAV")` carrying `beatKey`). Repeated `audioFile` paths within one storyboard deduplicate disk reads and parses deterministically.
  - Beat WAV bytes pass through WYSIWYG without silence trimming, per-clip RMS leveling, or intermediate PCM16 re-encoding.
- **Preparing external TTS or recorded clips:**
  - Convert `.mp3`/`.m4a` or wrap raw headerless PCM into `.wav` before passing to `beat.audioFile` (`f10` passes WAV audio WYSIWYG without silence trimming):
  ```bash
  # Convert MP3/M4A to WAV
  ffmpeg -y -i raw.mp3 audio/beat-01.wav
  # Wrap raw signed 16-bit PCM into WAV
  ffmpeg -y -f s16le -ar <rate> -ac <ch> -i raw.pcm audio/beat-01.wav
  ```
- **Narration mastering:**
  - Assembles beat clips onto the solved CFR frame grid (`0.000 ms` drift), keeping internal pre-resampled and assembled voice scratch files in IEEE float32 (`pcm_f32le`) into 2-pass `-16 LUFS` (`-1.5 dBTP`, `11 LU`) mastering and quantizing once to 48 kHz 16-bit stereo WAV. Voiceless timelines without music emit silent stereo with `normalizationType: "silent"`.
- **Music mixing (`storyboard.music`):**
  - FFmpeg decodes `.wav`/`.mp3`/`.flac`/`.m4a`, slices `startOffsetSec`, loops with a `50ms` crossfade (`loop: false` trims), and levels voice and music buses independently to `-16 LUFS` (`-1.5 dBTP` cap via 4x-oversampled `alimiter`).
  - Inter-beat pauses merge via `duckHoldSec` while silent `beat.durationSec` beats stay unducked; on voiceless timelines, active music renders unducked at `~ -16 + volumeDb` LUFS (`-22 LUFS` default).

## 6. Sidecar Captions (`.srt` / `.vtt`)

- Captions are sidecar-only: every beat with non-empty `beat.caption` emits a `CaptionCue` whose `endSec` clamps to the outgoing transition start when duration remains positive; omitting `beat.caption` emits no cue.
- `formatSrt(cues, options?)` and `formatVtt(cues, options?)` consume `checkResult.captionCues` and reject non-arrays with `INVALID_VALUE`. Both default `maxCharsPerLine` to `42` (min `10`) with Latin/CJK wrapping, monotonic ms clamping, VTT `&`/`<`/`>` escaping, and safe `cue.id`; empty cues return `""` and `"WEBVTT\n"`.
- Write sidecars atomically during render via `srtPath`/`vttPath` or CLI `--srt`/`--vtt`.

## 7. Audit, Render, Diagnostics & Errors

### Node API & CLI Contracts

- **Shared `BuiltDocument` & symmetric preflight gating:**
  - Both `checkVideo()` and `renderVideo()` hydrate `BuiltDocument` (`assets`, `fonts`, `bundledLatin`) relative to `baseDir ?? process.cwd()`, rejecting non-empty `assets` + `options.images` or non-empty `fonts`/explicit `bundledLatin` + `options.fonts` (`INVALID_VALUE`).
  - Both run spatial and static storyboard validation before any external audio file I/O (`storyboard.music` readability and `beat.audioFile` loading). When spatial or static errors exist, external audio I/O is skipped, both `audio` and `musicPath` are omitted from `VideoCheckResult`, and unloaded `audioFile` beats never emit false `MISSING_BEAT_DURATION`.
- **`checkVideo(docOrCompiled, storyboard, options?)`:**
  - Runs FFmpeg-free, network-free spatial, beat-WAV/music readability, and CFR timeline audits; accepts `DocumentInput | CompiledDocument` (reusing caller-owned `CompiledDocument` without disposing; rejects `fonts`/`images` options with it).
  - Returns `hasErrors`, `spatialSummary`, `spatialDiagnostics`, `videoReport` (`formatVideoAuditText()`, labeling audio beats as `audio` and timed beats as `duration`), and optional `captionCues` (omitted when spatial, static, or timing errors block timeline resolution), `audio` (`clips`, `beatDurations`, `stats`), and `musicPath`.
- **`renderVideo(documentInput, storyboard, options)`:**
  - Requires raw `DocumentSpec` or `BuiltDocument` (rejects `CompiledDocument` with `INVALID_VALUE`), rejects colliding or directory `outputPath`/`srtPath`/`vttPath`, and throws `VideoError("VIDEO_RENDER_BLOCKED")` before external audio I/O on spatial or static storyboard errors and before FFmpeg on timing errors.
  - Rasterizes across worker threads (`workers: 4`, `maxInFlight: 8`) and emits BT.709 H.264/AAC CFR `.mp4` (`+faststart`; `quality: "draft"` uses ultrafast CRF 23).
- **`f10 video check` & `f10 video render` CLI:**
  - Shares input resolution (`-` on at most one input) and repeatable `--font <path>` composition with `f10 check`/`render` (`references/diagnostics-and-cli.md` Section 4).
  - `render` rejects `-` on `-o`/`--srt`/`--vtt` and colliding output paths, resolves `F10_FFMPEG_PATH` from `cwd` when containing `/` or `\` (else `PATH`), and writes status to `stdout` with throttled progress (`200ms` TTY / `2000ms` non-TTY) to `stderr`.

### 20 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (12, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`.
- **Advisory warnings (8, non-blocking, CLI exit `0`):**
  - `UNREFERENCED_TARGET` (opt-in via `thresholds: { warnUnreferencedTargets: true }`; `report.unreferencedTargets` is always populated).
  - `HIGH_SPEECH_PACE` (measures `captionText` against `activeDurationSec`; default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`.
  - `MORPH_NO_MATCHED_TARGETS` (non-final `morph` has zero effective matched targets after `pairs`/`exclude` and falls back to `fade`; suppressed when `pairs` failed `UNKNOWN_TARGET`), `MORPH_TARGET_HIDDEN_ON_ENTRY` (destination slide owns an entrance on a morph-matched node, ancestor/subtree, or composite sub-targets).

### 7 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional context (`beatKey`, `exitCode`, `workerId`, `checkResult`), separate from core `ERROR_CODES` (`47`, `references/diagnostics-and-cli.md`):

- Audio files & WAV (exit `2`): `INVALID_WAV`, `AUDIO_FILE_NOT_FOUND`.
- FFmpeg, worker pool & cancellation (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`, `VIDEO_ABORTED` (unified across all caller `AbortSignal` cancellations; `renderVideo()` preserves `caller VIDEO_ABORTED > FFMPEG_FAILED > WORKER_FAILED` precedence).
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches `checkResult`).
