# Video Storyboards and Target Selectors Reference

Inspect full `"f10-engine/video"` storyboard and selector types in `node_modules/f10-engine/dist/video/*.d.ts`. For motion actions, camera `zoom`, and `morph`, see `references/video-motion.md`; for beat audio, music, captions, `checkVideo()`, `renderVideo()`, CLI, diagnostics, and `VideoError`, see `references/video-audio-and-cli.md`.

## 1. Entrypoints & Slide-to-Storyboard Join

`DocumentSpec` defines fixed-page layout and `StoryboardSpec` defines declarative timing and motion without hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically.

### Package Entrypoints (`"f10-engine/video"`)

- Browser bundle (`"browser"` export condition; see `dist/video/index.d.ts`): Exports storyboard builders, `target` selectors, `VIDEO_PRESETS`, audit constants and text formatter, and `.srt` and `.vtt` formatters with zero `node:*`, DOM, FFmpeg, or WASM import dependencies.
- Node bundle (`"node"` and `"default"` export conditions, Node `>=22.18.0`; see `dist/node/video/index.d.ts`): Re-exports all browser values plus `checkVideo()`, `renderVideo()`, `VideoError`, and `VIDEO_ERROR_CODES` guards without eagerly loading WASM on import.
- Non-Node runtimes: Resolve the `"browser"` export condition to avoid Node imports.

### Slide-to-Storyboard Join Contract

- Page pairing: Assign a unique `PageSpec.id` to every animated page and match each `scene.pageId` to that ID (`UNKNOWN_PAGE_ID` if missing).
- Element identity: Attach page-unique `NodeSpec.id` and inline `span({ id })` values (`references/primitives-and-layout.md` Section 1); adding `id` values never alters PDF or PPTX bytes.
- Unreferenced targets: Unused named nodes on referenced pages populate `videoReport.unreferencedTargets` (see `references/video-audio-and-cli.md` Section 4 for opt-in `UNREFERENCED_TARGET`).
- Morph target accounting: Non-final `morph` transitions count auto-matched IDs, explicit `pairs` endpoints, and valid `exclude` IDs as referenced; preempted shared IDs on the unpaired side stay unreferenced unless targeted elsewhere (`references/video-motion.md` Section 5).
- Leaf wrapper rule: When targeting a `chart()` or `image()` leaf by `id`, pass leaf options only and wrap externally (`box({ height }, chart(spec, { id }))`).
- Why external wrapping matters: Combining `BoxWrapperOptions` moves `id` onto the outer `box` and hides leaf sub-targets (`references/primitives-and-layout.md` Section 1).

## 2. Storyboard DSL, Canvas & Defaults

Builders `storyboard()`, `scene()`, and `beat()` validate plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` and returning deep-frozen specs (inspect full option and transition unions in `dist/video/builders.d.ts` and `dist/video/spec.d.ts`). For `StoryboardMusicSpec`, see `references/video-audio-and-cli.md` Section 1.

- Mutually exclusive beat duration: `beat.audioFile` and `beat.durationSec` cannot both be set (`F10Error("INVALID_VALUE")` upfront in both `beat()` and raw specs).
- Beat active window: `activeDurationSec` resolves from local `.wav` duration (`beat.audioFile`, relative to `baseDir`) or explicit `beat.durationSec` for silent or music-backed beats.
- Pure pause beat: Omitting `audioFile`, `durationSec`, and non-empty `caption` while setting `pauseAfter > 0` resolves to `activeDurationSec: 0`.
- Captioned beat without duration: A beat with non-empty `caption` lacking both `audioFile` and `durationSec` emits `MISSING_BEAT_DURATION`.
- Total beat duration: `activeDurationSec + pauseAfterSec` must stay `> 0`, else `INVALID_BEAT_TIMING`.
- Duplicate `beat.id` and `beatKey`: Duplicate `beat.id` or implicit-vs-explicit `scene-<si>.beat-<bi>` collisions throw `F10Error("INVALID_VALUE")` in `storyboard()` and emit `INVALID_BEAT_TIMING` on raw specs during static preflight (`references/video-audio-and-cli.md` Section 3).
- Whole-video budget: Optional `targetDurationSec` emits advisory `DURATION_BUDGET_EXCEEDED` when total duration exceeds it.
- Transitions: `scene.transition` accepts `"cut"`, `"fade"`, object-form `"slide"` with `direction`, or `"morph"` (shorthand string or object with `durationSec`, `exclude`, or `pairs`).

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

| Field                   | Default                                   |
| :---------------------- | :---------------------------------------- |
| `beatPauseSec`          | `0.35`                                    |
| `sceneEndPauseSec`      | `0.6`                                     |
| `transitionDurationSec` | `0.35` (`fade`, `slide`), `0.6` (`morph`) |
| `dimOpacity`            | `0.25`                                    |
| `releaseDurationSec`    | `0.25`                                    |
| `emphasisColor`         | `"#0F766E"`                               |
| `emphasisWashColor`     | `"#F5C54259"`                             |

When `transition.durationSec` is omitted, `fade` and `slide` use `defaults.transitionDurationSec ?? 0.35s` and `morph` uses `defaults.transitionDurationSec ?? 0.6s`, matching `defaults.sceneEndPauseSec` so `transition: "morph"` works out of the box.

### Canvas Resolution, Page-Aspect Default & `VIDEO_PRESETS`

- Canonical config: `storyboard()` accepts a `VIDEO_PRESETS` key or `{ widthPx, heightPx, fps }` (`VideoConfig`) and canonicalizes it onto `StoryboardSpec.video`.
- Domain bounds: Requires even `widthPx` and `heightPx` in `[2, 16384]`, frame bytes `<= 256 MiB`, and integer `fps` in `[1, 120]` (`INVALID_VIDEO_CONFIG` otherwise).
- When `storyboard.video` is omitted: Derives canvas dimensions from the first referenced scene's page aspect ratio at `1080px` short edge and `30fps` for final, or `720px` and `15fps` for draft.
- Derived rounding and clamping: Derived dimensions round to positive even integers clamped to `16_384px` and `256 MiB` (e.g., `960x540pt -> 1920x1080`, Letter -> `1080x1398`).
- When `quality: "draft"` or `--draft` is set: Downscales any valid `storyboard.video` to aspect-preserved `<= 720px` short edge and `<= 15fps`; invalid dimensions pass through unchanged so `INVALID_VIDEO_CONFIG` blocks during static preflight (`references/video-audio-and-cli.md` Section 3).

| Preset          | Resolution  | FPS  |
| :-------------- | :---------- | :--- |
| `1080p`         | `1920x1080` | `30` |
| `vertical1080p` | `1080x1920` | `30` |
| `square1080p`   | `1080x1080` | `30` |
| `portrait4x5`   | `1080x1350` | `30` |

## 3. Typed Target Selectors (`target` Namespace, 30 Methods)

Optionally inspect `compiled.targets()` (`references/diagnostics-and-cli.md` Section 1) when page IDs, node IDs, span IDs, SVG element IDs, labels, or indices are not already known from the authored spec. Inspect all 30 method signatures in `node_modules/f10-engine/dist/video/builders.d.ts`.

- Top-level, SVG, and Sankey path (5 methods): `target.node()`, `target.span()`, `target.svgElement()`, `target.chartRole()`, and `target.sankeyPath()`.
- Chart sub-targets (16 methods, optional trailing `part?: ChartPart`): Single-key selectors cover bar, stack category, bridge step, series, range, slice, donut center, treemap group, Sankey stage or node, and mark.
- Object-key chart selectors: Cover grouped bar, stacked segment, XY point, tile, and Sankey link.
- Tables, lists, and diagrams (9 methods): Cover table header rows, body rows, columns, and cells, list items, and diagram anchors, connectors, bus branches, and connector labels.

### Selector Resolution Rules

- `IndexOrName`: 0-based integers select positionally and emit `UNKNOWN_TARGET` if out of range; strings match exact case-sensitive labels (`UNKNOWN_TARGET` on 0 matches, `AMBIGUOUS_TARGET` on 2+).
- `target.span()`: Valid on `emphasisBox`, page-level `highlight`, and `zoom`; rejected on all 4 entrance actions and on empty-rect spans (`INCOMPATIBLE_ACTION_TARGET`).
- `target.svgElement()` matches: Selects uniquely named `<g>`, `<path>`, basic shapes (`<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, reported as `kind: "path"`), `<text>`, or `<image>` inside a named SVG `image` node.
- `target.svgElement()` exclusions: Ignores `<defs>`, `<clipPath>`, `<mask>`, and `<pattern>` descendants; missing IDs or raster/non-image nodes emit `UNKNOWN_TARGET`, and duplicate IDs emit `AMBIGUOUS_TARGET`.
- `target.sankeyNode()`: A bare string lowers to `{ nodeId }` in TS builders; raw JSON requires canonical `{ nodeId }` or `{ label }`.
- `target.sankeyPath()` input: Requires `>= 2` consecutive forward-linked Sankey nodes (`< 2` throws `F10Error("INVALID_VALUE")`); bare strings lower to `{ nodeId }` in TS builders while raw JSON requires `{ nodeId }` or `{ label }`.
- `target.sankeyPath()` resolution: Missing, reversed, or self links and non-Sankey charts emit `UNKNOWN_TARGET`; duplicate labels emit `AMBIGUOUS_TARGET`; supports `revealChart`, `reveal`, `highlight`, and `zoom` (`INCOMPATIBLE_ACTION_TARGET` elsewhere).
- `target.tableCell()`: `section` defaults to `"body"`; columns covered by `colSpan > 1` canonicalize to the owning cell's `colStart`.
- `groupedTreemap` `target.tile()`: Pass `{ group, item }` for numeric indices, because numeric `item` without `group`, unmatched labels, or `group` on ungrouped `treemap` emit `UNKNOWN_TARGET`.
- `groupedTreemap` unique string labels: Omit `group` on `target.tile()` only when the string `item` label is unique across all groups; duplicate labels emit `AMBIGUOUS_TARGET`.
- Diagram sub-selectors: `DiagramConnectorSelector` accepts a 0-based index, edge `{ fromAnchor, toAnchor }`, or bus `{ fromAnchor }`; `DiagramLabelSelector` accepts a 0-based index or `{ elementId }`.
