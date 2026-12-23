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
- Unused named nodes on referenced pages populate `videoReport.unreferencedTargets`; advisory `UNREFERENCED_TARGET` warnings stay off unless `thresholds: { warnUnreferencedTargets: true }` is set.
- When targeting a `chart()` or `image()` leaf by `id`, pass `{ id }` alone and wrap externally (`box({ height }, chart(spec, { id }))`). Never combine `BoxWrapperOptions` with `id` on `chart()` or `image()`, because that places `id` on the outer `box` and hides leaf sub-targets.

## 2. Storyboard DSL, Canvas & Defaults

Builders `storyboard(input)`, `scene(input)`, and `beat(input)` validate plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` and returning deep-frozen specs.

- **Scene & beat fields:** `scene` accepts `{ id?, pageId, transition?, beats }`; `beat` accepts `{ id?, caption?, say?, durationSec?, pauseAfter?, audioFile?, actions? }`. `SceneTransitionInput` accepts `"cut"`, `"fade"`, `{ type: "cut" }`, `{ type: "fade", durationSec? }`, or `{ type: "slide", direction: "left" | "right" | "up" | "down", durationSec? }`.
- **Beat duration precedence:** Resolved audio duration > `beat.durationSec` > silent `0s` (when resolved spoken text and `audioFile` are absent) > `--estimate` (`estimate: true`) > `MISSING_BEAT_DURATION`. Total beat duration (`speechDurationSec + pauseAfterSec`) must be `> 0` (`INVALID_BEAT_TIMING`). Silent timed beats (`voice` omitted + `beat.durationSec > 0`, no `caption`/`say`/`audioFile`) drive `speechDurationSec` keyless and offline without `--estimate`.
- **Duplicate `beat.id` & `beatKey`:** Duplicate `beat.id` and implicit-vs-explicit computed `beatKey` collisions (`scene-<si>.beat-<bi>`) throw `F10Error("INVALID_VALUE")` in `storyboard()` and emit `INVALID_BEAT_TIMING` on raw unbuilt specs in `checkVideo()` and `renderVideo()` (before TTS).
- **Whole-video budget:** Optional `targetDurationSec` emits advisory `DURATION_BUDGET_EXCEEDED` when total duration exceeds it.

### `StoryboardDefaultsSpec` Defaults

| Field                   | Default       |
| :---------------------- | :------------ |
| `beatPauseSec`          | `0.35`        |
| `sceneEndPauseSec`      | `0.6`         |
| `transitionDurationSec` | `0.35`        |
| `dimOpacity`            | `0.25`        |
| `releaseDurationSec`    | `0.25`        |
| `emphasisColor`         | `"#0F766E"`   |
| `emphasisWashColor`     | `"#F5C54259"` |

### Canvas Resolution, Page-Aspect Default & `VIDEO_PRESETS`

- **`StoryboardInput.video` vs `StoryboardSpec.video`:** `storyboard()` accepts a `VIDEO_PRESETS` key or `{ widthPx, heightPx, fps }` (`VideoConfig`) and canonicalizes it to `VideoConfig` on `StoryboardSpec.video`.
- **Domain bounds:** Even `widthPx`/`heightPx` in `[2, 16384]`, frame bytes `<= 256 MiB`, and integer `fps` in `[1, 120]` (`INVALID_VIDEO_CONFIG` otherwise).
- **Omitted `storyboard.video`:** Derives canvas dimensions from the first referenced scene's page aspect ratio at `1080px` short edge @ `30fps` for final (`720px` @ `15fps` for draft), rounded to positive even integers and clamped to `16_384px` / `256 MiB` (e.g., `960x540pt -> 1920x1080`, Letter -> `1080x1398`).
- **Draft downscaling (`quality: "draft"` / `--draft`):** Automatically downscales any valid `storyboard.video` to aspect-preserved `<= 720px` short edge and `<= 15fps`. Invalid dimensions pass through unchanged so `INVALID_VIDEO_CONFIG` blocks before TTS.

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

Call `compiled.targets()` (`references/diagnostics-and-cli.md`) to inspect exact page IDs, node IDs, span IDs, SVG element IDs, labels, and indices before authoring selectors.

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
- **`groupedTreemap` `target.tile`:** Pass `{ group, item }` for numeric indices; omit `group` only when the string `item` label is unique across all groups.
- **Diagram sub-selectors:** `DiagramConnectorSelector` accepts a 0-based index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `DiagramLabelSelector` accepts a 0-based index or `{ elementId }`.

## 4. Motion Vocabulary (7 Actions) & Transitions

### Shared Visibility, Exclusivity & Timing Rules

- **Scene-entry visibility:** Targets owned by any entrance start hidden at scene entry until their entrance begins; untargeted nodes stay visible from frame 0.
- **Single-entrance ownership:** Overlapping entrances on the same scene (whole-SVG `node` with `svgElement`, ancestor with descendant `svgElement`, or overlapping entries in `targets[]`) emit `DUPLICATE_ENTRANCE`.
- **`sankeyPath` DAG-frontier rule:** On `sankeyPath` entrances (`revealChart`/`reveal`) in beat `b`, links keep single-entrance ownership, while any whole `sankeyNode` (`part` omitted) entered in beat `< b` skips without delay.
  - Same-beat node reuse, partial-`part` overlap, direct `sankeyNode`/`sankeyStage` re-entry, or zero unentered items emit `DUPLICATE_ENTRANCE`.
- **Target exclusivity:** Passing `0` or `2+` of `target`, `targets`, or `rect` throws `F10Error("INVALID_VALUE")` for both built and raw specs. Empty `targets: []` is accepted by builders and emits `INCOMPATIBLE_ACTION_TARGET` in the resolver for both built and raw specs.
- **`until` & release:** On `highlight`, `emphasisBox`, and `zoom`, `until: "nextBeat"` (default) releases over `defaults.releaseDurationSec` (`0.25s`) at the next beat start; `until: "sceneEnd"` holds until scene end.
- **Fractional `at` / `untilAt`:** Supported on `highlight`, `emphasisBox`, and `zoom` (`at` in `[0, 1)`, `untilAt` in `(0, 1]`, `at < untilAt`), anchored to active beat duration (`speechDurationSec`—either voice audio duration or voiceless `beat.durationSec > 0`). Rejects `0s` active duration (`INVALID_BEAT_TIMING`), and forbids combining `at`/`untilAt` with `delaySec`, or `untilAt` with `until` (`INVALID_VALUE`).
- **Conflicts & advisory timing warnings:** Same-beat `CONFLICTING_ACTION` is window-overlap-aware, allowing disjoint fractional windows (`A -> B -> A`). Attention starting before its target's entrance emits advisory `ATTENTION_BEFORE_ENTRANCE`; actions running past beat end or transition start emit advisory `ACTION_EXCEEDS_BEAT`.

### Entrances (4)

All 4 entrance actions accept mutually exclusive `target` or `targets[]` (`{ effect, targets: [X], ...opts }` behaves identically to `{ effect, target: X, ...opts }`):

- **`reveal`:** Fades and translates any node, sub-target, `svgElement`, or `sankeyPath` (rejects `span`). Defaults to `from: "up"` (`12pt` travel when `from !== "none"`), `durationSec: 0.45`, and `staggerSec: 0` (parallel unless `> 0`). On `sankeyPath`, animates all unentered members together as one unit.
- **`revealRows`:** Staggers `table`/`list` nodes, table rows, or `listItem` targets (`includeHeader: false`, `staggerSec: 0.06`, `durationSec: 0.35`, `8pt` travel, flat DFS order on `list`), advancing one stagger slot across `targets[]`.
- **`revealChart`:** Animates chart `node`, any of the 15 data sub-targets (with `part` omitted), or `sankeyPath`, keeping `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0; rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes (`INCOMPATIBLE_ACTION_TARGET`).
  - `order?: RevealChartOrder` (`"category" | "series"`): Valid only on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (every element in `targets[]` must qualify; `INCOMPATIBLE_ACTION_TARGET` otherwise).
  - Multi-target `targets[]`: Staggers targets by `staggerSec` (defaulting to the first target's preset stagger; `0` concurrent), while each target retains its own preset defaults and auto-mark late-fade window. Explicit `staggerSec` and `durationSec` apply to both inter-target offsets and each target's internal items (except `sankeyPath` hops); use `targets[]` for atomic sub-targets, `sankeyPath` fan-outs, or parallel/same-preset charts, and use separate `revealChart` actions with `delaySec` when staggering heterogeneous whole charts.
  - Auto-mark late-fade: Whole-chart `revealChart` hides and late-fades unowned `mark` overlays in the final 40% of its last item duration without extending beat length; marks with explicit entrances (`draw`/`reveal`) yield without `DUPLICATE_ENTRANCE`. Sub-target `revealChart` never owns marks.
  - `sankeyPath` hop cadence: Each unentered hop runs sequentially over `durationSec`, decoupled from `staggerSec`, so `targets: [pathA, pathB]` with `staggerSec: 0` fans out concurrently without collapsing link wipes to `0s`.
  - Per-preset defaults `(durationSec, staggerSec)` and choreography:
    - `timelineBars`, `horizontalBars`, `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars` `(0.40, 0.06)`: Baseline scale + late-faded labels (stacked totals wait for final series).
    - `varianceBridge` `(0.45, 0.08)`: Connector stroke reveal, then baseline bar growth + late-faded labels.
    - `multiScenarioLines` `(0.55, 0.10)`: Arc-length stroke reveal with markers along stroke + late-faded labels.
    - `stackedArea` `(0.60, 0.00)`: Synchronized left-to-right plot-box wipe across all series + end labels.
    - `footballField` `(0.40, 0.07)`: Horizontal center-scaling range bars, midpoint diamond pop-in, then late-faded labels.
    - `scatter`, `bubble` `(0.35, 0.08)`: Centered scale + fade on points/bubbles + late-faded labels.
    - `pie`, `donut` `(0.35, 0.06)`: Center-scaled slices, outside leaders, labels, then trailing center text.
    - `treemap`, `groupedTreemap` `(0.35, 0.05)`: Visual `layoutOrder` scale+fade tiles (`treemapGroup` fades card + tiles).
    - `sankey` `(0.30, 0.25)`: Stage-by-stage vertical scaling + fade interleaved with left-to-right link wipes.
- **`draw`:** Arc-length stroke reveal (`staggerSec: 0.1`, `durationSec: 0.55`), advancing a sequential stagger slot across `targets[]`:
  - **Rules, charts & diagrams:** Supports `rule`, `multiScenarioLines` chart/series (`part` omitted or `"stroke"`), `referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay` (`part` omitted or `"stroke"`), `callout` (`part` omitted or `"leader"`), and `diagram` nodes, `diagramConnector`, or `diagramBusBranch`.
  - **Stroke choreography:** Arrowheads late-fade, line markers appear along the stroke, bus branches fan out per subpath, and diagram connector labels auto-fade unless explicitly owned.
  - **SVG `node` & `svgElement`:** Accepts `fillMode?: "traceThenFill" | "fade"` (default `"traceThenFill"`) and `order?: "sequential" | "parallel"` (default `"sequential"`).
  - Rejects raster images and requires every element in `targets[]` to be an SVG target when `fillMode` or `order` is set (`INCOMPATIBLE_ACTION_TARGET`).
  - `"traceThenFill"` traces stroked paths and visible fill shapes/text before cross-fading fills; `"fade"` traces authored strokes only and fades fill-only shapes and images.

### Attention (`highlight`, `emphasisBox`)

- **`highlight` sub-target peer dimming:** Dims sibling peers to `dimOpacity` (`0.25`) on chart sub-targets (chrome stays at `1.0`), `sankeyPath`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, `diagramAnchor`, `diagramConnector`, or `diagramBusBranch`.
  - Within one `highlight`, distinct `sankeyPath`s or path+member selectors union-deduplicate; duplicate identical/aliased entries or overlapping same-beat `highlight`s sharing expanded members emit `CONFLICTING_ACTION`.
  - Body `tableCell` (`section: "body"`) keeps header rows at `1.0` and dims untargeted body cells (include column `0` in `targets` to keep row labels undimmed); header `tableCell` (`section: "header"`) dims untargeted header and body cells. `diagramAnchor` keeps ancestor and descendant anchors at `1.0`.
- **`highlight` page-level spotlight:** Pass `node`, `span`, `svgElement`, mixed `targets[]` (positive area / non-empty rects), or positive `rect`.
  - Optional `padding` defaults to `4` (block/`svgElement`) or `1.5` (`span`); `radius` defaults to `4` (block/`svgElement`) or `2` (`span`).
  - Dims surrounding page regions to `dimOpacity` using the page fill below `emphasisBox`, without double-weighting multi-line `span` rects.
- **`highlight` validation & cross-fade:** `padding`/`radius` require `rect` or all `node`/`span`/`svgElement` selectors (throws `F10Error("INVALID_VALUE")` otherwise). `chartRole`, `diagramConnectorLabel`, zero-area `node`/`svgElement` targets, and empty-rect `span`s emit `INCOMPATIBLE_ACTION_TARGET`. Abutting same-pool transitions (`until: "nextBeat"` -> `delaySec: 0`, or `untilAt === at`) couple ramp-in and release without ambient brightness dips.
- **`emphasisBox`:** Draws a post-page overlay above any page spotlight on any target other than `sankeyPath` (`INCOMPATIBLE_ACTION_TARGET`), or on an explicit positive `rect` (rejects empty-rect `span` and zero-area `svgElement`).
  - Defaults: `style: "box"` (`"underline"` | `"wash"`), `strokeWidth: 2.0`, `fillBlend: "auto"` (`"multiply"` | `"screen"` | `"sourceOver"`), and `durationSec: 0.35`.
  - Padding/radius defaults: `padding` is `4` on blocks, `1.5` on `span`, or `1.0` on `span` `"underline"`; `radius` is `4` on blocks or `2.0` on `span`.
  - `"box"` and `"underline"` default `strokeColor` to `defaults.emphasisColor` (`"box"` accepts optional `fillColor`; `"underline"` rejects `fillColor`). `"wash"` defaults `fillColor` to `defaults.emphasisWashColor` and rejects `strokeColor` and `strokeWidth` (`INVALID_VALUE`).
  - `fillBlend: "auto"` resolves `"multiply"` on light pages and `"screen"` on dark pages; `"underline"` and `"wash"` sweep RTL on RTL spans. Multi-line `span` fills composite without overlap seams, while `underline`/`box` strokes reveal sequentially across wrapped lines.

### Camera (`zoom`)

- **Options & targets:** Pass mutually exclusive `target`, `targets[]` (union rect), or in-page `rect` (`x >= 0`, `y >= 0`, inside page bounds). Defaults to `paddingPt: 24` (`0` for exact framing), `maxZoom: 3.5` (range `(1, 64]`), and `durationSec: 0.6` (`>= 0`).
  - Valid targets: `node`, `span`, `svgElement`, all 16 chart sub-targets (with `part` omitted), `sankeyPath`, `diagramAnchor`, `table*`, `listItem`, and `diagramConnectorLabel` with positive area. Explicit `ChartPart`, `chartRole`, `diagramConnector`, `diagramBusBranch`, missing/zero-area target rects (including `sankeyPath`s with no positive-area member rects), and out-of-page rects emit `INCOMPATIBLE_ACTION_TARGET`.
- **Pre-framing & hard cuts (`durationSec: 0`):** On beat 0 (`delaySec: 0` or `at: 0`), pre-frames the incoming `slide`/`fade` transition at the target pose; later in a scene, performs an instant camera cut (including short final beats where release starts immediately).
- **Same-beat camera conflicts:** On the single camera track, disjoint fractional windows (`at`/`untilAt`) are valid in any array order. Overlapping windows, omitted `untilAt` before a later `at`, or `delaySec` alongside another `zoom` emit `CONFLICTING_ACTION`.
- **Framing & continuity:** Framing expands to canvas aspect ratio (e.g., zoomed portrait pages fill widescreen width) and composes with `highlight` spotlights and `emphasisBox`.
  - Abutting cross-beat (`until: "nextBeat"` + `delaySec: 0`, `untilAt: 1` + `pauseAfter: 0` + `at: 0`, or `until: "sceneEnd"` -> next `zoom`) and intra-beat (`untilAt === at`) handoffs pan directly `A -> B` without bounce; gapped `untilAt` releases to full page mid-beat.

### Cross-Page Transitions

- `fade` and `slide` consume the final beat's `pauseAfter`; `pauseAfter < transitionDurationSec` fails with `INVALID_TRANSITION_DURATION`.
- The final scene always resolves to `cut`. `until: "sceneEnd"` states (`zoom`, `highlight`, `emphasisBox`) persist across outgoing `fade`/`slide` transitions, while `until: "nextBeat"` and `untilAt` releases finish before transition start.

## 5. Voice-Over, TTS Providers, Cache & Audio Mastering

- **`caption`, `pronunciations` & `say`:** `beat.caption` supplies both sidecar cues and default TTS text after single-pass longest-first `pronunciations` expansion (ASCII word boundaries on word-character edges). Setting `beat.say` supplies verbatim whitespace-normalized TTS text and skips `pronunciations`.

### `VoiceSpec` Providers (4)

| Provider      | Default model            | Env API key          | Key notes                                                                  |
| :------------ | :----------------------- | :------------------- | :------------------------------------------------------------------------- |
| `gemini`      | `gemini-3.8-flash-tts`   | `GEMINI_API_KEY`     | `voiceId` (prebuilt, `voice_...`, `voicekey_...`), `style`, `languageCode` |
| `elevenlabs`  | `eleven_multilingual_v2` | `ELEVENLABS_API_KEY` | `voiceId`, `speed`, `continuity`                                           |
| `openai`      | `gpt-4o-mini-tts`        | `OPENAI_API_KEY`     | `voiceId`, `speed`, `baseUrl`, `instructions`                              |
| `prerecorded` | none                     | none                 | Loads `.wav` from disk on every run                                        |

- **`voice.speed` (`[0.25, 4.0]`, default `1.0`):** Scales `--estimate` durations, is included in TTS cache keys across providers, and transmits to `elevenlabs` and `openai`; `gemini` omits `speed` from API requests.
- **`openai` custom `baseUrl`:** Rejects embedded URL credentials (`INVALID_VALUE`) and never auto-forwards `OPENAI_API_KEY` to loopback or plaintext `http:` hosts; pass explicit `ttsOptions.apiKey` when local servers require auth.
- **Per-beat `.wav` & `prerecorded`:** `beat.audioFile` overrides TTS on any provider (resolved from `baseDir`). `prerecorded` falls back to `<baseDir>/<voice.baseDir ?? ".">/<beatKey>.wav` (`beatKey` = `beat.id` or `scene-<si>.beat-<bi>`; `beat.id` cannot contain `/`, `\`, or `\0`, and cannot equal `.` or `..`).
- **Concurrency & retries:**
  - Cold TTS defaults to `concurrency = 2` for `gemini` and `4` for `elevenlabs`/`openai` (override via `options.concurrency`).
  - `ttsOptions` defaults to `timeoutMs: 120_000`, `maxRetries: 2`, and `retryBaseDelayMs: 1_500`, retrying HTTP `408`/`429`/`5xx` and network errors while honoring `Retry-After` and Gemini `RetryInfo` delays (failing fast if server delay exceeds `timeoutMs`).
- **Cache & offline/estimate modes:**
  - Synthesized audio commits atomically to `<baseDir>/.f10-cache/tts/` (override via `options.cacheDir` relative to `baseDir`, or CLI `F10_TTS_CACHE_DIR` relative to `cwd`), keyed by SHA-256 of provider, model, voice settings, spoken/continuity text, and trim profile.
  - `--offline` (`offline: true`) fails on uncached beats (`TTS_CACHE_MISS`) with zero network calls; `--estimate` (`estimate: true`) estimates `150` WPM / `250` CJK CPM and renders silent narration. Use at most one of `--offline` or `--estimate`; never combine both.
- **Trimming & narration mastering:**
  - `trim` (default `true`; non-boolean throws `INVALID_VALUE`) trims silence (`-42 dBFS`, `35ms`/`50ms` pads) and levels RMS to `-20 dBFS` (`±4 dB` clamp, `-1 dBFS` peak ceiling, `-50 dBFS` gate). Enable trimming for `prerecorded` and `beat.audioFile` clips via `trimPrerecorded: true`.
  - Narration masters to 48 kHz stereo WAV at `-16 LUFS` (`-1.5 dBTP`, `11 LU`); voiceless timelines without music emit silent stereo with `normalizationType: "silent"`.
- **Music mixing (`storyboard.music`):**
  - FFmpeg decodes `.wav`/`.mp3`/`.flac`/`.m4a`, slices `startOffsetSec`, loops with a `50ms` crossfade (`loop: false` trims), and levels voice and music buses independently to `-16 LUFS` (`-1.5 dBTP` cap).
  - Inter-beat pauses merge via `duckHoldSec` while silent timed beats stay unducked; under `--estimate` or voiceless timelines, active music renders unducked at `~ -16 + volumeDb` LUFS (`-22 LUFS` default).

## 6. Sidecar Captions (`.srt` / `.vtt`)

- Captions are sidecar-only: every beat with non-empty `beat.caption` emits a `CaptionCue` whose `endSec` clamps to the outgoing transition start when duration remains positive; omitting `beat.caption` emits no cue.
- `formatSrt(cues, options?)` and `formatVtt(cues, options?)` consume `checkResult.captionCues` and reject non-arrays with `INVALID_VALUE`. Both default `maxCharsPerLine` to `42` (min `10`) with Latin/CJK wrapping, monotonic ms clamping, VTT `&`/`<`/`>` escaping, and safe `cue.id`; empty cues return `""` and `"WEBVTT\n"`.
- Write sidecars atomically during render via `srtPath`/`vttPath` or CLI `--srt`/`--vtt`.

## 7. Audit, Render, Diagnostics & Errors

### Node API & CLI Contracts

- **Shared `BuiltDocument` & music gates:**
  - Both `checkVideo()` and `renderVideo()` hydrate `BuiltDocument` (`assets`, `fonts`, `bundledLatin`) relative to `baseDir ?? process.cwd()`, rejecting non-empty `assets` + `options.images` or non-empty `fonts`/explicit `bundledLatin` + `options.fonts` (`INVALID_VALUE`).
  - Both validate `storyboard.music` readability FFmpeg-free before TTS (`AUDIO_FILE_NOT_FOUND`).
- **`checkVideo(docOrCompiled, storyboard, options?)`:** Runs FFmpeg-free spatial, audio/estimate, and CFR timeline audits. Accepts `DocumentInput | CompiledDocument` (reusing caller-owned `CompiledDocument` without disposing; rejects `fonts`/`images` options with it), skips TTS when spatial or static storyboard errors are present (falling back to estimate durations, matching `renderVideo()`), and returns `captionCues`, optional `musicPath`, and `videoReport` (`formatVideoAuditText()`).
- **`renderVideo(documentInput, storyboard, options)`:**
  - Requires raw `DocumentSpec` or `BuiltDocument` (rejects `CompiledDocument` with `INVALID_VALUE`), rejects colliding or directory `outputPath`/`srtPath`/`vttPath`, and throws `VideoError("VIDEO_RENDER_BLOCKED")` before TTS on spatial or static storyboard errors and before FFmpeg on timing errors.
  - Rasterizes across worker threads (`workers: 4`, `maxInFlight: 8`) and emits BT.709 H.264/AAC CFR `.mp4` (`+faststart`; `quality: "draft"` uses ultrafast CRF 23).
- **`f10 video check` & `f10 video render` CLI:**
  - Accept `.json`, `-` (stdin on at most one input), or `.js`/`.mjs`/`.cjs`/`.ts`/`.mts` modules; repeatable `--font <path>` composes additively after `BuiltDocument.fonts`; both resolve `F10_TTS_CACHE_DIR` from `cwd` (default `<storyboardDir>/.f10-cache/tts`).
  - `render` rejects `-` on `-o`/`--srt`/`--vtt` and colliding output paths, resolves `F10_FFMPEG_PATH` from `cwd` when containing `/` or `\` (else `PATH`), and writes status to `stdout` with throttled progress (`200ms` TTY / `2000ms` non-TTY) to `stderr`.

### 18 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (12, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`.
- **Advisory warnings (6, non-blocking, CLI exit `0`):**
  - `UNREFERENCED_TARGET` (opt-in via `thresholds: { warnUnreferencedTargets: true }`; `report.unreferencedTargets` is always populated).
  - `HIGH_SPEECH_PACE` (default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`.

### 12 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional context (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`, `workerId`, `checkResult`), separate from core `ERROR_CODES` (`47`, `references/diagnostics-and-cli.md`):

- Audio & TTS (exit `2`): `INVALID_WAV`, `TTS_AUTH_MISSING`, `TTS_REQUEST_FAILED`, `TTS_TIMEOUT`, `TTS_INVALID_RESPONSE`, `AUDIO_FILE_NOT_FOUND`.
- Cache (exit `2`): `TTS_CACHE_MISS`, `TTS_CACHE_CORRUPT`.
- FFmpeg & worker pool (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`.
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches `checkResult`).
