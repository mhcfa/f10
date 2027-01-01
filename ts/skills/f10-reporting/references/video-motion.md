# Video Motion, Camera, and Transitions Reference

Inspect full action and transition types in `node_modules/f10-engine/dist/video/*.d.ts`. For storyboard DSL, defaults, and `target.*` selectors, see `references/video-storyboards.md`; for beat audio, captions, `checkVideo()`, `renderVideo()`, CLI, diagnostics, and `VideoError`, see `references/video-audio-and-cli.md`.

## 1. Shared Visibility, Exclusivity & Timing Rules (7 Actions)

- Scene-entry visibility: Targets owned by any entrance start hidden at scene entry until their entrance begins; untargeted nodes stay visible from frame 0.
- Single-entrance ownership: Overlapping entrances on the same scene (whole-SVG `node` with `svgElement`, ancestor with descendant `svgElement`, or overlapping entries in `targets[]`) emit `DUPLICATE_ENTRANCE`.
- `sankeyPath` DAG-frontier rule: On `sankeyPath` `revealChart` or `reveal` entrances in beat `b`, links keep single-entrance ownership while any whole `sankeyNode` (`part` omitted) entered in beat `< b` skips without delay.
- `sankeyPath` duplicate errors: Same-beat node reuse, partial-`part` overlap, direct `sankeyNode` or `sankeyStage` re-entry, or zero unentered items emit `DUPLICATE_ENTRANCE`.
- Target exclusivity: Passing `0` or `2+` of `target`, `targets`, or `rect` throws `F10Error("INVALID_VALUE")` for built and raw specs; empty `targets: []` passes builders and emits `INCOMPATIBLE_ACTION_TARGET` in the resolver.
- `until` and release: On `highlight`, `emphasisBox`, and `zoom`, default `until: "nextBeat"` releases over `defaults.releaseDurationSec` (`0.25s`) at the next beat start, while `until: "sceneEnd"` holds until scene end.
- Fractional `at` and `untilAt`: Supported on `highlight`, `emphasisBox`, and `zoom` with `at` in `[0, 1)`, `untilAt` in `(0, 1]`, and `at < untilAt`, anchored to active beat duration (`beat.audioFile` WAV length or explicit `beat.durationSec > 0`).
- Fractional timing errors: Rejects `0s` active duration with `INVALID_BEAT_TIMING`, and forbids combining `at` or `untilAt` with `delaySec`, or `untilAt` with `until` (`INVALID_VALUE`).
- Window-aware conflicts: Same-beat `CONFLICTING_ACTION` checks window overlap, allowing disjoint fractional windows (`A -> B -> A`).
- Advisory timing warnings: Attention starting before its target's entrance emits `ATTENTION_BEFORE_ENTRANCE`; actions running past beat end or transition start emit `ACTION_EXCEEDS_BEAT`.

## 2. Entrances (4 Actions)

All 4 entrance actions accept mutually exclusive `target` or `targets[]` (`targets: [X]` behaves identically to `target: X`) and reject `target.span` (`references/video-storyboards.md` Section 3).

### `reveal`

- Fades and translates any node, sub-target, `svgElement`, or `sankeyPath`; defaults to `from: "up"` with `12pt` travel when `from !== "none"`, `durationSec: 0.45`, and `staggerSec: 0` (parallel unless `> 0`).
- On `sankeyPath`, animates all unentered members together as one unit.

### `revealRows`

- Staggers `table` or `list` nodes, table rows, or `listItem` targets in flat DFS order, advancing one stagger slot across `targets[]`.
- Defaults: `includeHeader: false`, `staggerSec: 0.06`, `durationSec: 0.35`, and `8pt` travel.

### `revealChart`

- Valid targets: `effect: "revealChart"` animates a chart `node`, any of the 15 data sub-targets without `part`, or `sankeyPath`, keeping `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0.
- Rejected targets (`INCOMPATIBLE_ACTION_TARGET`): Rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes.
- `order?: RevealChartOrder`: `"category"` or `"series"` is valid only on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (every element in `targets[]` must qualify, else `INCOMPATIBLE_ACTION_TARGET`).
- Multi-target defaults (omitted timing): When `staggerSec` and `durationSec` are omitted, inter-target starts offset by the first target's preset stagger while each target keeps its own preset defaults and auto-mark late-fade window.
- Explicit `staggerSec` on `targets[]`: Explicit `staggerSec` where `0` runs concurrently overrides inter-target start offsets across all targets and internal item stagger on non-`sankeyPath` targets (`sankeyPath` hops ignore `staggerSec`).
- Explicit `durationSec` on `targets[]`: Explicit `durationSec` overrides item and per-hop `sankeyPath` duration across every target without altering inter-target start offsets; use separate `revealChart` actions with `delaySec` to decouple inter-chart offsets from internal item stagger.
- Auto-mark late-fade: Whole-chart `revealChart` hides and late-fades unowned `mark` overlays in the final 40% of its last item duration without extending beat length.
- Explicit mark ownership: Marks with explicit `draw` or `reveal` entrances yield without `DUPLICATE_ENTRANCE`, and sub-target `revealChart` never owns marks.
- `sankeyPath` hop cadence: Each unentered hop runs sequentially over `durationSec` independently of `staggerSec`, so `targets: [pathA, pathB]` with `staggerSec: 0` fans out concurrently without collapsing link wipes to `0s`.

Per-preset defaults `(durationSec, staggerSec)` and choreography:

| Presets                                                                                | `(durationSec, staggerSec)` | Choreography                                                                                                                               |
| :------------------------------------------------------------------------------------- | :-------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------- |
| `timelineBars`, `horizontalBars`                                                       | `(0.40, 0.06)`              | Baseline scale + lollipop dot pop-in (`ChartPart::Marker` over `0.35..1.0`, no-op on `"bar"`) + late-faded labels                          |
| `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars` | `(0.40, 0.06)`              | Baseline scale + late-faded labels (stacked totals wait for final series)                                                                  |
| `varianceBridge`                                                                       | `(0.45, 0.08)`              | Connector stroke reveal, then baseline bar growth + late-faded labels                                                                      |
| `multiScenarioLines`, `xyLines`                                                        | `(0.55, 0.10)`              | Arc-length stroke reveal with markers along stroke + late-faded labels                                                                     |
| `stackedArea`                                                                          | `(0.60, 0.00)`              | Synchronized left-to-right plot-box wipe across all series + end labels                                                                    |
| `footballField`                                                                        | `(0.40, 0.07)`              | Horizontal `baseline`-anchored bars (center-scale in `"uniform"`, midpoint-expand in `"diverging"`) + midpoint diamond + late-faded labels |
| `scatter`, `bubble`                                                                    | `(0.35, 0.08)`              | Centered scale + fade on points and bubbles + late-faded labels                                                                            |
| `pie`, `donut`                                                                         | `(0.35, 0.06)`              | Center-scaled slices, outside leaders, labels, then trailing center text                                                                   |
| `treemap`, `groupedTreemap`                                                            | `(0.35, 0.05)`              | Visual `layoutOrder` scale + fade tiles (`treemapGroup` fades card and tiles)                                                              |
| `sankey`                                                                               | `(0.30, 0.25)`              | Stage-by-stage vertical scaling + fade interleaved with left-to-right link wipes                                                           |

### `draw`

- Defaults: `effect: "draw"` performs an arc-length stroke reveal (`staggerSec: 0.1`, `durationSec: 0.55`), advancing one sequential stagger slot across `targets[]`.
- Supported vector targets: Supports `rule`, `referenceLine`, `categoryLine`, `growthArrow`, `diagram` nodes, `diagramConnector`, and `diagramBusBranch`.
- Supported `part` vector targets: Supports `multiScenarioLines`, `xyLines`, and `lineOverlay` with `part` omitted or `"stroke"`, plus `callout` with `part` omitted or `"leader"`.
- Stroke choreography: Arrowheads late-fade, line markers appear along the stroke, bus branches fan out per subpath, and diagram connector labels auto-fade unless explicitly owned.
- When targeting SVG `node` or `svgElement`: Accepts `fillMode` defaulting to `"traceThenFill"` with alternative `"fade"`, and `order` defaulting to `"sequential"` with alternative `"parallel"`.
- SVG option guards: Rejects raster images and requires every element in `targets[]` to be an SVG target whenever `fillMode` or `order` is set (`INCOMPATIBLE_ACTION_TARGET`).
- `fillMode` behavior: `"traceThenFill"` traces stroked paths and visible fill shapes and text before cross-fading fills; `"fade"` traces authored strokes only and fades fill-only shapes and images.

## 3. Attention (2 Actions)

### `highlight`

#### Sub-Target Peer Dimming

- Peer dimming: Dims sibling peers to `dimOpacity` defaulting to `0.25` on chart sub-targets (chrome stays `1.0`), `sankeyPath`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, `diagramAnchor`, `diagramConnector`, or `diagramBusBranch`.
- `sankeyPath` union vs conflict: Within one `highlight`, distinct `sankeyPath`s or path-plus-member selectors union-deduplicate; duplicate aliased entries or overlapping same-beat `highlight`s sharing expanded members emit `CONFLICTING_ACTION`.
- Table body vs header dimming: Pure body `tableCell` (`section: "body"`) or `tableBodyRow` targets leave header dimming inactive so header rows stay at `1.0` while untargeted body cells dim.
- Table header activation: Including `tableColumn`, `tableHeaderRow`, or header `tableCell` (`section: "header"`) dims untargeted header cells alongside body cells.
- Preserving row labels without dimming headers: Target that body row's label `tableCell` explicitly in `targets[]`.
- Diagram anchors: `diagramAnchor` keeps ancestor and descendant anchors at `1.0`.

#### Page-Level Spotlight

- Spotlight targets: Pass `node`, `span`, `svgElement`, positive-area mixed `targets[]`, or a positive `rect`.
- Spotlight padding and radius: `padding` defaults to `4` on block or `svgElement` and `1.5` on `span`; `radius` defaults to `4` on block or `svgElement` and `2` on `span`.
- Spotlight compositing: Dims surrounding page regions to `dimOpacity` using the page fill below `emphasisBox` without double-weighting multi-line `span` rects.
- Validation: `padding` and `radius` require `rect` or all `node`, `span`, and `svgElement` selectors, throwing `F10Error("INVALID_VALUE")`; `chartRole`, `diagramConnectorLabel`, and zero-area `node` or `svgElement` targets emit `INCOMPATIBLE_ACTION_TARGET` (see `references/video-storyboards.md` Section 3 for `target.span`).

#### Zero-Flash Handoffs

To cross-fade consecutive same-pool highlights without flashing to `1.0`, make their timing boundaries abut exactly; any gap releases toward `1.0` before re-dimming:

- Across beats: Keeping default `until: "nextBeat"` on the outgoing beat and starting the incoming highlight at `at: 0` or `delaySec: 0` couples continuously, whereas gaps like `untilAt: 0.94` to `at: 0.08` release and flash.
- Within a beat: Matching `untilAt` and the next `at` identically (e.g., `0.5` to `0.5`) cross-fades cleanly without `CONFLICTING_ACTION`, whereas gapped splits such as `0.48` to `0.52` release and flash.
- Delayed handoffs into the next beat: Repeating the outgoing target at `at: 0, untilAt: X` and starting the new target at `at: X` holds focus continuously until `X`.
- Shared table pool: Rows, cells, and columns on one table share one spotlight pool, so abutting row-to-column or cell-to-column handoffs cross-fade cleanly and simultaneous `targets[]` take their union.
- Holding on `until: "sceneEnd"`: Adding another same-pool `highlight` keeps the earlier target lit alongside the new one rather than replacing it; use `until: "nextBeat"` to move focus.

### `emphasisBox`

- Targets: Draws a post-page overlay above any page spotlight on any target except `sankeyPath` or on an explicit positive `rect`, emitting `INCOMPATIBLE_ACTION_TARGET` on `sankeyPath` and zero-area `svgElement` (`references/video-storyboards.md` Section 3 for `target.span`).
- Core defaults: `style: "box"` alternatively `"underline"` or `"wash"`, `strokeWidth: 2.0`, `fillBlend: "auto"` alternatively `"multiply"`, `"screen"`, or `"sourceOver"`, and `durationSec: 0.35`.
- Padding and radius: `padding` defaults to `4` on blocks, `1.5` on `span`, or `1.0` on `span` `"underline"`; `radius` defaults to `4` on blocks or `2.0` on `span`.
- Style color rules: `"box"` and `"underline"` default `strokeColor` to `defaults.emphasisColor` (`"box"` allows optional `fillColor`, `"underline"` rejects `fillColor`); `"wash"` defaults `fillColor` to `defaults.emphasisWashColor` and rejects `strokeColor` and `strokeWidth`, throwing `INVALID_VALUE`.
- Blend and RTL sweep: `fillBlend: "auto"` resolves `"multiply"` on light pages and `"screen"` on dark pages; `"underline"` and `"wash"` sweep RTL on RTL spans.
- Multi-line `span` rendering: Multi-line `span` fills composite seamlessly, while `underline` and `box` strokes reveal sequentially across wrapped lines.

## 4. Camera (`zoom`)

- Target input: `effect: "zoom"` accepts mutually exclusive `target`, union-rect `targets[]`, or an in-page `rect` (`x >= 0`, `y >= 0`, inside page bounds).
- Framing defaults: `paddingPt` defaults to `24` (`0` for exact framing), `maxZoom` defaults to `3.5` in range `(1, 64]`, and `durationSec` defaults to `0.6` and must stay `>= 0`.
- Valid targets: `node`, `span`, `svgElement`, all 16 chart sub-targets (`part` omitted), `sankeyPath`, `diagramAnchor`, `table*`, `listItem`, and positive-area `diagramConnectorLabel`.
- Rejected targets: Explicit `ChartPart`, `chartRole`, `diagramConnector`, `diagramBusBranch`, missing or zero-area target rects (including `sankeyPath`s with no positive-area members), and out-of-page rects emit `INCOMPATIBLE_ACTION_TARGET`.
- Beat-0 pre-framing: With `durationSec: 0` and `delaySec: 0` or `at: 0` on beat 0, pre-frames the incoming `slide`, `fade`, or `morph` transition at the target pose (see Section 5 for optical dolly).
- Mid-scene hard cuts (`durationSec: 0`): After beat 0, performs an instant camera cut, including short final beats where release starts immediately.
- Same-beat camera conflicts: Disjoint fractional windows (`at` and `untilAt`) are valid in any array order; overlapping windows, omitted `untilAt` before a later `at`, or `delaySec` alongside another `zoom` emit `CONFLICTING_ACTION`.
- Aspect expansion: Framing expands to canvas aspect ratio (e.g., zoomed portrait pages fill widescreen width) and composes with `highlight` spotlights and `emphasisBox`.
- Cross-beat continuity: Abutting cross-beat handoffs (`until: "nextBeat"` + `delaySec: 0`, `untilAt: 1` + `pauseAfter: 0` + `at: 0`, or `until: "sceneEnd"` to next `zoom`) pan directly `A -> B` without bounce.
- Intra-beat continuity: Matching `untilAt === at` pans directly `A -> B`, whereas a gapped `untilAt` releases to full page mid-beat.

## 5. Cross-Page Transitions & Morph

### Cross-Page Transitions (`cut`, `fade`, `slide`, `morph`)

- Pause budget: `fade`, `slide`, and `morph` consume the final beat's `pauseAfter`; `pauseAfter < transitionDurationSec` fails with `INVALID_TRANSITION_DURATION`.
- Duration defaults: `0.35s` for `fade` and `slide`, and `0.6s` for `morph` from `StoryboardDefaultsSpec` (`references/video-storyboards.md` Section 2).
- Final scene: Always resolves to `cut`, producing zero transition frames and never suppressing `UNREFERENCED_TARGET`.
- Attention persistence: `until: "sceneEnd"` states (`zoom`, `highlight`, `emphasisBox`) persist across outgoing `fade`, `slide`, and `morph` transitions, whereas `until: "nextBeat"` and `untilAt` releases finish before transition start.

### Morph Matching, `exclude` & `pairs`

`transition: "morph"` or `{ type: "morph", durationSec?, exclude?, pairs? }` animates matched actors in page-point space across consecutive slides, falling back to `fade` when zero painted matched nodes are active.

- Matching Steps 1–2: Match 1:1 page-unique `NodeSpec.id` targets with explicit `pairs` taking precedence over automatic same-ID matching.
- Matching Step 3: Runs only on matched `diagram` pairs across same-size pages to auto-pair unclaimed `box.anchor` and matched connector-label nodes (unnamed or cross-ID named).
- `exclude`: Opts specific `NodeSpec.id`s out of automatic same-ID and diagram-scoped matching; each ID must be non-empty, unique, disjoint from `pairs`, and present on at least one side (`UNKNOWN_TARGET` if missing on both).
- Node-only exclusion: Excluding a `box` or `diagram` does not exclude independently matched descendants, though excluding a `diagram` skips all Step 3 diagram-scoped anchor and label pairing.
- `pairs`: Pairs outgoing `from` to incoming `to`, preempting automatic same-ID matching on both endpoints without needing `exclude` (self-pairs, swaps, chains, and cycles are valid).
- `pairs` validation: Duplicate `from` or `to`, invalid IDs, or `exclude ∩ pairs` conflicts fail fast with `F10Error("INVALID_VALUE")`, missing endpoints emit `UNKNOWN_TARGET`, and empty arrays canonicalize away.

### Semantic Chart & Diagram Morphing

- Semantic chart keys across all 18 presets and 11 marks: Cross-page items match by unique authored key (category, label, series, `nodeId`, or mark `(kind, label)`) rather than positional index.
- Unmatched chart items: Duplicate keys on either slide and unlabeled `scatter` or `bubble` points exit and enter instead of morphing.
- Closed-contour morphing: Interpolates single-subpath closed shapes (`Rect`, `Circle`, `Polygon`, closed `Path`) across chart families; 2-subpath hollow donut rings cross-fade in 1:1 morphs.
- `OneLevel` split sources: `timelineBars`, `horizontalBars`, `varianceBridge`, `treemap`, `pie`, `donut`, uniform-bar `footballField`, and 1-series `scatter` or `bubble` split 1-to-N into or merge N-to-1 from `TwoLevel` presets.
- `TwoLevel` merge counterparts: `stacked*Bars`, `grouped*Bars`, `groupedTreemap`, and multi-series `scatter` or `bubble`; `multiScenarioLines`, `stackedArea`, `xyLines`, `sankey`, and diverging or dumbbell `footballField` never split or merge.
- Split and merge pairing: Pairs first on unique parent group key (category, treemap group, or multi-series XY series), falling back chart-wide to series or item keys only when parent-group matching yields zero groups.
- Hollow donut split: Splits into `N >= 2` annular sub-wedges and keeps a hole-preserving fallback at `N == 1`.
- Live numeric data-label ticking: Interpolates computed chart value labels when `prefix`, `suffix`, `separator`, `ValueFormatSpec`, and sign mode match (capping decimals at `max(decA, decB)`), silently falling back to cross-fade on incompatible formats or missing glyphs.
- Semantic diagram morphing: Cross-page `edge` connectors pair on unique ordered `(from.anchor, to.anchor)`, `bus` connectors on unique `from.anchor`, and `bus` branches on unique `branch.to.anchor`; duplicate connector keys exit and enter.

### Optical Dolly, Fallbacks & Morph Audit

- Optical dolly: Same-size `morph` smoothly interpolates `zoom` camera poses using optical dolly interpolation, including beat-0 `durationSec: 0` pre-framing.
- Static audit: Emits advisory `MORPH_NO_MATCHED_TARGETS` when zero effective matches remain and `MORPH_TARGET_HIDDEN_ON_ENTRY` in `to_page` AST pre-order (cross-ID messages format `"fromId" -> "toId"`; attention-only actions `highlight`, `emphasisBox`, and `zoom` stay warning-free; see `references/video-audio-and-cli.md` Section 4).

Matched actors fall back silently from page-point vector morphing to View-Transition compositing on any trigger below:

| Trigger category         | Condition causing View-Transition fallback                                                            |
| :----------------------- | :---------------------------------------------------------------------------------------------------- |
| Page & transform         | Differing page sizes, or non-pure-translation endpoint scales                                         |
| Stroke & kind            | Partial `draw` or stroke reveals, or mismatched node kinds                                            |
| `image`                  | Asset swaps, `fill` vs `cover` or `contain` fit changes, or active `svgElement` overrides             |
| `chart`                  | Partial visible non-opacity overrides (pure opacity and `highlight` overrides stay vector)            |
| Containers, list & table | `stack`, `row`, `grid`, `layer`, `list`, and `table` nodes unless elided as unpainted layout wrappers |
