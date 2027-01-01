# Video Storyboards and Target Selectors Reference

Author declarative `"f10-engine/video"` storyboards, canvas presets, defaults, and typed `target.*` selectors from `f10` documents. Inspect full TypeScript signatures in `node_modules/f10-engine/dist/video/*.d.ts`. For motion actions, camera `zoom`, transitions, and semantic `morph`, see `references/video-motion.md`; for beat `.wav` audio, background music, sidecar captions, `checkVideo()`/`renderVideo()`, `f10 video` CLI, diagnostics, and `VideoError`, see `references/video-audio-and-cli.md`.

## 1. Entrypoints & Slide-to-Storyboard Join

`DocumentSpec` defines fixed-page layout and `StoryboardSpec` defines declarative timing and motion without hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically (for captions and audio mastering, see `references/video-audio-and-cli.md`).

### Package Entrypoints (`"f10-engine/video"`)

- **Browser bundle (`"browser"` export condition):** Exposes `storyboard`, `scene`, `beat`, `target`, `VIDEO_PRESETS`, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, `isVideoAuditDiagnosticCode`, `formatVideoAuditText`, `formatSrt`, and `formatVtt` with zero `node:*`, DOM, FFmpeg, or WASM dependencies on import.
- **Node bundle (`"node"` and `"default"` export conditions, Node `>=22.18.0`):** Re-exports all browser values plus `checkVideo`, `renderVideo`, `VIDEO_ERROR_CODES`, `VideoError`, `isVideoError`, and `isVideoErrorCode` without eagerly loading WASM on import. Non-Node runtimes must resolve the `"browser"` export condition to avoid Node imports.

### Slide-to-Storyboard Join Contract

- Assign a unique `PageSpec.id` to every animated page and match each `scene.pageId` to that ID (`UNKNOWN_PAGE_ID` if missing).
- Attach page-unique `NodeSpec.id` and inline `span({ id })` values (`references/primitives-and-layout.md` Section 1) to targetable elements. Adding `id` values does not alter PDF or PPTX output bytes.
- Unused named nodes on referenced pages populate `videoReport.unreferencedTargets` (see `references/video-audio-and-cli.md` Section 4 for opt-in `UNREFERENCED_TARGET`).
  - Non-final `morph` transitions count auto-matched IDs, explicit `pairs` endpoints, and valid `exclude` IDs as referenced; preempted shared IDs on the unpaired side remain unreferenced unless targeted elsewhere (see `references/video-motion.md` Section 5).
- When targeting a `chart()` or `image()` leaf by `id`, pass leaf options only (`{ id, fit?, label? }`) and wrap externally (`box({ height }, chart(spec, { id }))`), because adding `BoxWrapperOptions` moves `id` onto the outer `box` and hides leaf sub-targets (`references/primitives-and-layout.md` Section 1).

## 2. Storyboard DSL, Canvas & Defaults

Builders `storyboard(input)`, `scene(input)`, and `beat(input)` validate plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` and returning deep-frozen specs. For background music (`StoryboardMusicSpec`), see `references/video-audio-and-cli.md` Section 1.

- **Scene & beat fields:**
  - `scene` accepts `{ id?, pageId, transition?, beats }`; `beat` accepts `{ id?, caption?, audioFile?, durationSec?, pauseAfter?, actions? }`. `audioFile` and `durationSec` are mutually exclusive (`F10Error("INVALID_VALUE")` upfront in both `beat()` and raw specs).
  - `SceneTransitionInput` accepts `"cut"`, `"fade"`, `"morph"`, `{ type: "cut" }`, `{ type: "fade", durationSec? }`, `{ type: "slide", direction: "left" | "right" | "up" | "down", durationSec? }`, or `{ type: "morph", durationSec?, exclude?, pairs? }`.
- **Beat timing & `activeDurationSec`:** Each beat's active window (`activeDurationSec`) comes from either its local `.wav` duration (`beat.audioFile`, resolved relative to `baseDir`) or explicit `beat.durationSec` (silent/music-backed beats). A pure pause beat (no `audioFile`, no `durationSec`, no non-empty `caption`, `pauseAfter > 0`) resolves to `activeDurationSec: 0`; a beat with non-empty `caption` lacking both `audioFile` and `durationSec` emits `MISSING_BEAT_DURATION`. Total beat duration (`activeDurationSec + pauseAfterSec`) must be `> 0` (`INVALID_BEAT_TIMING`).
- **Duplicate `beat.id` & `beatKey`:** Duplicate `beat.id` and implicit-vs-explicit computed `beatKey` collisions (`scene-<si>.beat-<bi>`) throw `F10Error("INVALID_VALUE")` in `storyboard()` and emit `INVALID_BEAT_TIMING` on raw unbuilt specs during static preflight (`references/video-audio-and-cli.md` Section 3).
- **Whole-video budget:** Optional `targetDurationSec` emits advisory `DURATION_BUDGET_EXCEEDED` when total duration exceeds it.

### Minimal Storyboard Example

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

When `transition.durationSec` is omitted, `fade`/`slide` resolve to `defaults.transitionDurationSec ?? 0.35s` and `morph` resolves to `defaults.transitionDurationSec ?? 0.6s` (aligned with `defaults.sceneEndPauseSec: 0.6s` so `transition: "morph"` works out of the box).

### Canvas Resolution, Page-Aspect Default & `VIDEO_PRESETS`

- **`StoryboardInput.video` vs `StoryboardSpec.video`:** `storyboard()` accepts a `VIDEO_PRESETS` key or `{ widthPx, heightPx, fps }` (`VideoConfig`) and canonicalizes it to `VideoConfig` on `StoryboardSpec.video`.
- **Domain bounds:** Even `widthPx`/`heightPx` in `[2, 16384]`, frame bytes `<= 256 MiB`, and integer `fps` in `[1, 120]` (`INVALID_VIDEO_CONFIG` otherwise).
- **When `storyboard.video` is omitted:** Derives canvas dimensions from the first referenced scene's page aspect ratio at `1080px` short edge @ `30fps` for final (`720px` @ `15fps` for draft), rounded to positive even integers and clamped to `16_384px` / `256 MiB` (e.g., `960x540pt -> 1920x1080`, Letter -> `1080x1398`).
- **When `quality: "draft"` / `--draft` is set:** Automatically downscales any valid `storyboard.video` to aspect-preserved `<= 720px` short edge and `<= 15fps`. Invalid dimensions pass through unchanged so `INVALID_VIDEO_CONFIG` blocks during static preflight (`references/video-audio-and-cli.md` Section 3).

| Preset          | Resolution  | FPS  |
| :-------------- | :---------- | :--- |
| `1080p`         | `1920x1080` | `30` |
| `vertical1080p` | `1080x1920` | `30` |
| `square1080p`   | `1080x1080` | `30` |
| `portrait4x5`   | `1080x1350` | `30` |

## 3. Typed Target Selectors (`target` Namespace, 30 Methods)

Optionally inspect `compiled.targets()` (`references/diagnostics-and-cli.md` Section 1) when resolved page IDs, node IDs, span IDs, SVG element IDs, labels, or indices are not already known from the authored spec.

- **Top-level, SVG & Sankey path (5):** `target.node(id)`, `target.span(id)`, `target.svgElement(id, elementId)`, `target.chartRole(id, role)`, `target.sankeyPath(id, nodes)`.
- **Chart sub-targets (16, all accept optional trailing `part?: ChartPart`):**
  - Single-key `(id, key, part?)`: `target.bar`, `target.stackCategory`, `target.bridgeStep`, `target.series`, `target.range`, `target.slice`, `target.donutCenter(id, part?)`, `target.treemapGroup`, `target.sankeyStage`, `target.sankeyNode`, `target.mark`.
  - Object-key `(id, selector, part?)`: `target.groupedBar(id, { category, series }, part?)`, `target.stackedSegment(id, { category, series }, part?)`, `target.xyPoint(id, { series, point }, part?)`, `target.tile(id, item | { group?, item }, part?)`, `target.sankeyLink(id, { sourceId, targetId }, part?)`.
- **Tables, lists & diagrams (9):** `target.tableHeaderRow(id, row)`, `target.tableBodyRow(id, row)`, `target.tableColumn(id, column)`, `target.tableCell(id, { row, column, section? })`, `target.listItem(id, item)`, `target.diagramAnchor(id, anchor)`, `target.diagramConnector(id, connector)`, `target.diagramBusBranch(id, connector, branch)`, `target.diagramConnectorLabel(id, { connector, branch?, label })`.

### Selector Resolution Rules

- **`IndexOrName`:** 0-based integers select positionally (`UNKNOWN_TARGET` if out of range); strings match exact case-sensitive labels (`UNKNOWN_TARGET` on 0 matches, `AMBIGUOUS_TARGET` on 2+).
- **`target.span(id)`:** Valid on `emphasisBox`, page-level `highlight`, and `zoom`. Rejected on all 4 entrance actions and on empty-rect spans (`INCOMPATIBLE_ACTION_TARGET`).
- **`target.svgElement(id, elementId)`:**
  - Matches uniquely named `<g>`, `<path>`, basic shapes (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, reported as `kind: "path"`), `<text>`, or `<image>` inside a named SVG `image` node.
  - Excludes `<defs>`, `<clipPath>`, `<mask>`, and `<pattern>` descendants. Missing IDs or raster/non-image nodes emit `UNKNOWN_TARGET`; duplicate IDs emit `AMBIGUOUS_TARGET`.
- **`target.sankeyNode(id, node, part?)`:** In TS builders, a bare string lowers to `{ nodeId }`; raw JSON requires canonical `{ nodeId } | { label }`.
- **`target.sankeyPath(id, nodes)`:** Requires `>= 2` consecutive forward-linked Sankey nodes (`< 2` throws `F10Error("INVALID_VALUE")`; bare strings lower to `{ nodeId }`, raw JSON requires `{ nodeId } | { label }`). Missing/reversed/self links or non-Sankey charts emit `UNKNOWN_TARGET`; duplicate labels emit `AMBIGUOUS_TARGET`; supports `revealChart`, `reveal`, `highlight`, and `zoom` (`INCOMPATIBLE_ACTION_TARGET` elsewhere).
- **`target.tableCell`:** `section` defaults to `"body"`. Columns covered by `colSpan > 1` canonicalize to the owning cell's `colStart`.
- **`groupedTreemap` `target.tile`:** Pass `{ group, item }` for numeric indices (numeric `item` without `group`, unmatched labels, or specifying `group` on ungrouped `treemap` emit `UNKNOWN_TARGET`); omit `group` only when the string `item` label is unique across all groups (duplicate labels emit `AMBIGUOUS_TARGET`).
- **Diagram sub-selectors:** `DiagramConnectorSelector` accepts a 0-based index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `DiagramLabelSelector` accepts a 0-based index or `{ elementId }`.
