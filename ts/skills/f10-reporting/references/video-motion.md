# Video Motion, Camera, and Transitions Reference

Declarative motion vocabulary (7 Actions), camera `zoom`, cross-page transitions (`cut`, `fade`, `slide`), and semantic `morph` choreography for `"f10-engine/video"`. Inspect full action and transition types in `node_modules/f10-engine/dist/video/*.d.ts`. For storyboard DSL, defaults, and `target.*` selectors, see `references/video-storyboards.md`; for beat audio, captions, `checkVideo()`/`renderVideo()`, CLI, diagnostics, and `VideoError`, see `references/video-audio-and-cli.md`.

## 1. Shared Visibility, Exclusivity & Timing Rules (7 Actions)

- **Scene-entry visibility:** Targets owned by any entrance start hidden at scene entry until their entrance begins; untargeted nodes stay visible from frame 0.
- **Single-entrance ownership:** Overlapping entrances on the same scene (whole-SVG `node` with `svgElement`, ancestor with descendant `svgElement`, or overlapping entries in `targets[]`) emit `DUPLICATE_ENTRANCE`.
- **`sankeyPath` DAG-frontier rule:** On `sankeyPath` entrances (`revealChart`/`reveal`) in beat `b`, links keep single-entrance ownership, while any whole `sankeyNode` (`part` omitted) entered in beat `< b` skips without delay.
  - Same-beat node reuse, partial-`part` overlap, direct `sankeyNode`/`sankeyStage` re-entry, or zero unentered items emit `DUPLICATE_ENTRANCE`.
- **Target exclusivity:** Passing `0` or `2+` of `target`, `targets`, or `rect` throws `F10Error("INVALID_VALUE")` for both built and raw specs. Empty `targets: []` is accepted by builders and emits `INCOMPATIBLE_ACTION_TARGET` in the resolver for both built and raw specs.
- **`until` & release:** On `highlight`, `emphasisBox`, and `zoom`, `until: "nextBeat"` (default) releases over `defaults.releaseDurationSec` (`0.25s`) at the next beat start; `until: "sceneEnd"` holds until scene end.
- **Fractional `at` / `untilAt`:** Supported on `highlight`, `emphasisBox`, and `zoom` (`at` in `[0, 1)`, `untilAt` in `(0, 1]`, `at < untilAt`), anchored to active beat duration (`beat.audioFile` WAV length or explicit `beat.durationSec > 0`).
  - Rejects `0s` active duration (`INVALID_BEAT_TIMING`) and forbids combining `at`/`untilAt` with `delaySec`, or `untilAt` with `until` (`INVALID_VALUE`).
- **Conflicts & advisory timing warnings:** Same-beat `CONFLICTING_ACTION` is window-overlap-aware, allowing disjoint fractional windows (`A -> B -> A`). Attention starting before its target's entrance emits advisory `ATTENTION_BEFORE_ENTRANCE`; actions running past beat end or transition start emit advisory `ACTION_EXCEEDS_BEAT`.

## 2. Entrances (4 Actions)

All 4 entrance actions accept mutually exclusive `target` or `targets[]` (`{ effect, targets: [X], ...opts }` behaves identically to `{ effect, target: X, ...opts }`) and reject `target.span` (`references/video-storyboards.md` Section 3).

### `reveal`

- Fades and translates any node, sub-target, `svgElement`, or `sankeyPath`. Defaults to `from: "up"` (`12pt` travel when `from !== "none"`), `durationSec: 0.45`, and `staggerSec: 0` (parallel unless `> 0`).
- On `sankeyPath`, animates all unentered members together as one unit.

### `revealRows`

- Staggers `table`/`list` nodes, table rows, or `listItem` targets (`includeHeader: false`, `staggerSec: 0.06`, `durationSec: 0.35`, `8pt` travel, flat DFS order on `list`), advancing one stagger slot across `targets[]`.

### `revealChart`

- `effect: "revealChart"` animates a chart `node`, any of the 15 data sub-targets (with `part` omitted), or `sankeyPath`, keeping `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0; rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes (`INCOMPATIBLE_ACTION_TARGET`).
- **`order?: RevealChartOrder` (`"category" | "series"`):** Valid only on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (every element in `targets[]` must qualify; `INCOMPATIBLE_ACTION_TARGET` otherwise).
- **Multi-target `targets[]` timing:**
  - When `staggerSec` and `durationSec` are omitted: inter-target starts offset by the first target's preset stagger while each target retains its own preset `durationSec`/`staggerSec` defaults and auto-mark late-fade window.
  - When `staggerSec` or `durationSec` is explicit: `staggerSec` (`0` runs targets concurrently) overrides both inter-target start offsets across all targets (including `sankeyPath`) and internal item stagger on non-`sankeyPath` targets, while `sankeyPath` hops ignore `staggerSec`. Explicit `durationSec` overrides item duration across every target (including per-hop `sankeyPath` duration) without changing inter-target start offsets. Use separate `revealChart` actions with `delaySec` to decouple inter-chart offsets from internal item stagger.
- **Auto-mark late-fade:** Whole-chart `revealChart` hides and late-fades unowned `mark` overlays in the final 40% of its last item duration without extending beat length; marks with explicit entrances (`draw`/`reveal`) yield without `DUPLICATE_ENTRANCE`. Sub-target `revealChart` never owns marks.
- **`sankeyPath` hop cadence:** Each unentered hop runs sequentially over `durationSec`, decoupled from `staggerSec`, so `targets: [pathA, pathB]` with `staggerSec: 0` fans out concurrently without collapsing link wipes to `0s`.

Per-preset defaults `(durationSec, staggerSec)` and choreography:

| Presets                                                                                | `(durationSec, staggerSec)` | Choreography                                                                                                                                                      |
| :------------------------------------------------------------------------------------- | :-------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `timelineBars`, `horizontalBars`                                                       | `(0.40, 0.06)`              | Baseline scale + lollipop dot pop-in (`ChartPart::Marker` over `0.35..1.0`, no-op on `"bar"` style) + late-faded labels                                           |
| `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars` | `(0.40, 0.06)`              | Baseline scale + late-faded labels (stacked totals wait for final series)                                                                                         |
| `varianceBridge`                                                                       | `(0.45, 0.08)`              | Connector stroke reveal, then baseline bar growth + late-faded labels                                                                                             |
| `multiScenarioLines`, `xyLines`                                                        | `(0.55, 0.10)`              | Arc-length stroke reveal with markers along stroke + late-faded labels                                                                                            |
| `stackedArea`                                                                          | `(0.60, 0.00)`              | Synchronized left-to-right plot-box wipe across all series + end labels                                                                                           |
| `footballField`                                                                        | `(0.40, 0.07)`              | Horizontal `baseline`-anchored range bars (center-scaling in `"uniform"`, expanding from midpoint in `"diverging"`) + midpoint diamond pop-in + late-faded labels |
| `scatter`, `bubble`                                                                    | `(0.35, 0.08)`              | Centered scale + fade on points/bubbles + late-faded labels                                                                                                       |
| `pie`, `donut`                                                                         | `(0.35, 0.06)`              | Center-scaled slices, outside leaders, labels, then trailing center text                                                                                          |
| `treemap`, `groupedTreemap`                                                            | `(0.35, 0.05)`              | Visual `layoutOrder` scale+fade tiles (`treemapGroup` fades card + tiles)                                                                                         |
| `sankey`                                                                               | `(0.30, 0.25)`              | Stage-by-stage vertical scaling + fade interleaved with left-to-right link wipes                                                                                  |

### `draw`

- `effect: "draw"` performs an arc-length stroke reveal (`staggerSec: 0.1`, `durationSec: 0.55`), advancing a sequential stagger slot across `targets[]`.
- **Rules, charts & diagrams:** Supports `rule`, `multiScenarioLines` / `xyLines` chart/series (`part` omitted or `"stroke"`), `referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay` (`part` omitted or `"stroke"`), `callout` (`part` omitted or `"leader"`), and `diagram` nodes, `diagramConnector`, or `diagramBusBranch`.
- **Stroke choreography:** Arrowheads late-fade, line markers appear along the stroke, bus branches fan out per subpath, and diagram connector labels auto-fade unless explicitly owned.
- **When targeting SVG `node` or `svgElement`:** Accepts `fillMode?: "traceThenFill" | "fade"` (default `"traceThenFill"`) and `order?: "sequential" | "parallel"` (default `"sequential"`).
  - Rejects raster images and requires every element in `targets[]` to be an SVG target when `fillMode` or `order` is set (`INCOMPATIBLE_ACTION_TARGET`).
  - `"traceThenFill"` traces stroked paths and visible fill shapes/text before cross-fading fills; `"fade"` traces authored strokes only and fades fill-only shapes and images.

## 3. Attention (2 Actions)

### `highlight`

- **Sub-target peer dimming:** Dims sibling peers to `dimOpacity` (`0.25`) on chart sub-targets (chrome stays at `1.0`), `sankeyPath`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, `diagramAnchor`, `diagramConnector`, or `diagramBusBranch`.
  - Within one `highlight`, distinct `sankeyPath`s or path+member selectors union-deduplicate; duplicate identical/aliased entries or overlapping same-beat `highlight`s sharing expanded members emit `CONFLICTING_ACTION`.
  - Pure body `tableCell` (`section: "body"`) or `tableBodyRow` targets leave header dimming inactive so header rows stay at `1.0` while untargeted body cells dim; including `tableColumn`, `tableHeaderRow`, or header `tableCell` (`section: "header"`) activates header-section dimming on untargeted header cells alongside body dimming (to keep a row's label cell undimmed without dimming headers, target that body `tableCell` explicitly in `targets[]`). `diagramAnchor` keeps ancestor and descendant anchors at `1.0`.
- **Page-level spotlight:** Pass `node`, `span`, `svgElement`, mixed `targets[]` (positive area / non-empty rects), or positive `rect`.
  - Optional `padding` defaults to `4` (block/`svgElement`) or `1.5` (`span`); `radius` defaults to `4` (block/`svgElement`) or `2` (`span`).
  - Dims surrounding page regions to `dimOpacity` using the page fill below `emphasisBox`, without double-weighting multi-line `span` rects.
- **Validation:** `padding` and `radius` require `rect` or all `node`/`span`/`svgElement` selectors (`F10Error("INVALID_VALUE")` otherwise). `chartRole`, `diagramConnectorLabel`, and zero-area `node`/`svgElement` targets emit `INCOMPATIBLE_ACTION_TARGET` (for `target.span` rules, see `references/video-storyboards.md` Section 3).
- **Zero-flash handoffs:** To cross-fade consecutive same-pool highlights without flashing to `1.0`, make their timing boundaries abut exactly; any gap releases toward `1.0` before re-dimming.
  - Across beats: Keeping `until: "nextBeat"` (the default) on the outgoing beat and starting the incoming highlight at `at: 0` or `delaySec: 0` couples the handoff continuously, whereas margin gaps such as `untilAt: 0.94` to `at: 0.08` release and flash.
  - Within a beat: Matching `untilAt` and the next `at` identically (for example `untilAt: 0.5` to `at: 0.5`) cross-fades cleanly without emitting `CONFLICTING_ACTION`, whereas gapped splits such as `0.48` to `0.52` release and flash.
  - Delayed handoffs into the next beat: Repeating the outgoing target at `at: 0, untilAt: X` and starting the new target at `at: X` holds focus continuously until `X` without undimming.
  - Across table targets: Rows, cells, and columns on one table share one spotlight pool, so abutting row-to-column or cell-to-column handoffs cross-fade cleanly and simultaneous `targets[]` take their union.
  - When holding focus on `until: "sceneEnd"`: Adding another same-pool `highlight` keeps the earlier target lit alongside the new one rather than replacing it; use `until: "nextBeat"` to move focus.

### `emphasisBox`

- Draws a post-page overlay above any page spotlight on any target other than `sankeyPath` (`INCOMPATIBLE_ACTION_TARGET`), or on an explicit positive `rect` (rejects zero-area `svgElement`; for `target.span`, see `references/video-storyboards.md` Section 3).
- Defaults: `style: "box"` (`"underline"` | `"wash"`), `strokeWidth: 2.0`, `fillBlend: "auto"` (`"multiply"` | `"screen"` | `"sourceOver"`), and `durationSec: 0.35`.
- Padding/radius defaults: `padding` is `4` on blocks, `1.5` on `span`, or `1.0` on `span` `"underline"`; `radius` is `4` on blocks or `2.0` on `span`.
- `"box"` and `"underline"` default `strokeColor` to `defaults.emphasisColor` (`"box"` accepts optional `fillColor`; `"underline"` rejects `fillColor`). `"wash"` defaults `fillColor` to `defaults.emphasisWashColor` and rejects `strokeColor` and `strokeWidth` (`INVALID_VALUE`).
- `fillBlend: "auto"` resolves `"multiply"` on light pages and `"screen"` on dark pages; `"underline"` and `"wash"` sweep RTL on RTL spans. Multi-line `span` fills composite without overlap seams, while `underline`/`box` strokes reveal sequentially across wrapped lines.

## 4. Camera (`zoom`)

- **Options & targets:** `effect: "zoom"` accepts mutually exclusive `target`, `targets[]` (union rect), or in-page `rect` (`x >= 0`, `y >= 0`, inside page bounds). Defaults to `paddingPt: 24` (`0` for exact framing), `maxZoom: 3.5` (range `(1, 64]`), and `durationSec: 0.6` (`>= 0`).
  - Valid targets: `node`, `span`, `svgElement`, all 16 chart sub-targets (with `part` omitted), `sankeyPath`, `diagramAnchor`, `table*`, `listItem`, and `diagramConnectorLabel` with positive area.
  - Rejected targets (`INCOMPATIBLE_ACTION_TARGET`): explicit `ChartPart`, `chartRole`, `diagramConnector`, `diagramBusBranch`, missing or zero-area target rects (including `sankeyPath`s with no positive-area members), and out-of-page rects.
- **Pre-framing & hard cuts (`durationSec: 0`):** On beat 0 (`delaySec: 0` or `at: 0`), pre-frames the incoming `slide`/`fade`/`morph` transition at the target pose (see Section 5 for same-size `morph` optical dolly); later in a scene, performs an instant camera cut (including short final beats where release starts immediately).
- **Same-beat camera conflicts:** On the single camera track, disjoint fractional windows (`at`/`untilAt`) are valid in any array order. Overlapping windows, omitted `untilAt` before a later `at`, or `delaySec` alongside another `zoom` emit `CONFLICTING_ACTION`.
- **Framing & continuity:** Framing expands to canvas aspect ratio (e.g., zoomed portrait pages fill widescreen width) and composes with `highlight` spotlights and `emphasisBox`.
  - Abutting cross-beat (`until: "nextBeat"` + `delaySec: 0`, `untilAt: 1` + `pauseAfter: 0` + `at: 0`, or `until: "sceneEnd"` -> next `zoom`) and intra-beat (`untilAt === at`) handoffs pan directly `A -> B` without bounce; gapped `untilAt` releases to full page mid-beat.

## 5. Cross-Page Transitions & Morph

### Cross-Page Transitions (`cut`, `fade`, `slide`, `morph`)

- `fade`, `slide`, and `morph` consume the final beat's `pauseAfter`; `pauseAfter < transitionDurationSec` fails with `INVALID_TRANSITION_DURATION`.
- Duration defaults (`0.35s` for `fade`/`slide`, `0.6s` for `morph`) resolve from `StoryboardDefaultsSpec` (`references/video-storyboards.md` Section 2).
- The final scene always resolves to `cut` (producing zero transition frames and never suppressing `UNREFERENCED_TARGET`).
- `until: "sceneEnd"` states (`zoom`, `highlight`, `emphasisBox`) persist across outgoing `fade`/`slide`/`morph` transitions, while `until: "nextBeat"` and `untilAt` releases finish before transition start.

### Morph Matching, `exclude` & `pairs`

`transition: "morph"` or `{ type: "morph", durationSec?, exclude?, pairs? }` animates matched actors directly in page-point space across consecutive slides, falling back to `fade` when zero painted matched nodes are active.

- **Matching precedence:** Steps 1–2 match 1:1 page-unique `NodeSpec.id` targets (`explicit pairs > automatic same-ID`); Step 3 runs only on matched `diagram` pairs across same-size pages to auto-pair unclaimed `box.anchor` and matched connector-label nodes (unnamed or cross-ID named).
- **`exclude?: readonly string[]`:** Opts specific `NodeSpec.id`s out of automatic same-ID and diagram-scoped matching. Exclusion is node-only (excluding a `box` or `diagram` container does not exclude independently matched descendants, though excluding a `diagram` skips all Step 3 diagram-scoped anchor/label pairing). Each ID must be non-empty, unique, disjoint from `pairs`, and present on at least one side (`UNKNOWN_TARGET` if missing on both).
- **`pairs?: readonly { from: string; to: string }[]`:** Pairs outgoing `from` to incoming `to`, preempting automatic same-ID matching on both endpoints without needing `exclude` (self-pairs, swaps, chains, and cycles are valid). Duplicate `from`/`to`, invalid IDs, or `exclude ∩ pairs` conflicts fail fast with `F10Error("INVALID_VALUE")`; missing endpoints emit `UNKNOWN_TARGET`; empty arrays canonicalize away.

### Semantic Chart & Diagram Morphing

- **Semantic chart matching (all 18 presets & 11 marks):** Cross-page chart items match by unique authored semantic key (category/label/series/`nodeId`/mark `(kind, label)`) rather than positional index; duplicate keys on either slide and unlabeled `scatter`/`bubble` points exit and enter instead of morphing.
- **Closed-contour morphing:** Interpolates single-subpath closed shapes (`Rect`, `Circle`, `Polygon`, closed `Path`) across chart families; 2-subpath hollow donut rings cross-fade in 1:1 morphs.
- **1-to-N split & N-to-1 merge:** Activates between `OneLevel` (`timelineBars`, `horizontalBars`, `varianceBridge`, `treemap`, `pie`, `donut`, uniform-bar `footballField`, 1-series `scatter`/`bubble`) and `TwoLevel` (`stacked*Bars`, `grouped*Bars`, `groupedTreemap`, multi-series `scatter`/`bubble`) presets; `multiScenarioLines`, `stackedArea`, `xyLines`, `sankey`, and diverging/dumbbell `footballField` never split or merge.
  - Pairs first on unique parent group key (category, treemap group, or multi-series XY series), falling back chart-wide to series/item keys only when parent-group matching yields zero groups; hollow donut rings split into `N >= 2` annular sub-wedges and keep a hole-preserving fallback at `N == 1`.
- **Live numeric data-label ticking:** Interpolates computed chart value labels when `prefix`, `suffix`, `separator`, `ValueFormatSpec`, and sign mode match (capping decimals at `max(decA, decB)`), silently falling back to cross-fade on incompatible formats or missing font glyphs.
- **Semantic diagram morphing:** Cross-page `edge` connectors pair on unique ordered `(from.anchor, to.anchor)`, `bus` connectors on unique `from.anchor`, and `bus` branches on unique `branch.to.anchor`; duplicate connector keys exit and enter.

### Optical Dolly, Fallbacks & Morph Audit

- **Optical dolly:** Same-size `morph` smoothly interpolates `zoom` camera poses using optical dolly interpolation (including beat-0 `durationSec: 0` pre-framing).
- **Silent View-Transition fallbacks:** Matched actors fall back silently from page-point vector morphing to View-Transition compositing on differing page sizes, non-pure-translation endpoint scales, partial `draw`/stroke reveals, mismatched node kinds, `image` asset swaps / `fill <-> cover|contain` fit changes / active `svgElement` overrides, `chart` partial visible non-opacity overrides (pure opacity/`highlight` overrides stay vector), and `stack`/`row`/`grid`/`layer`/`list`/`table` nodes (unless elided as unpainted layout wrappers).
- **Static audit:** Emits advisory `MORPH_NO_MATCHED_TARGETS` when zero effective matches remain, and `MORPH_TARGET_HIDDEN_ON_ENTRY` in `to_page` AST pre-order (cross-ID messages format `"fromId" -> "toId"`; attention-only actions `highlight`, `emphasisBox`, and `zoom` remain warning-free). For full trigger and suppression rules, see `references/video-audio-and-cli.md` Section 4.
