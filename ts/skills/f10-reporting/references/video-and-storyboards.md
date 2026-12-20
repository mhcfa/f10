# Structured Video and Storyboards Reference

Author audio-driven narrated MP4 briefings and `.srt`/`.vtt` sidecars from `f10` slide decks using `"f10-engine/video"` and the `f10 video` CLI.

## 1. Mental Model, Entrypoints & Target Join

Keep layout and motion separate: author fixed-page slides as a canonical `DocumentSpec` and pair them with a declarative `StoryboardSpec` free of hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically.

### Video-First Authoring Philosophy

- Share structured data, theme objects, chart builders, and formatting helpers across PDF reports, PPTX decks, and videos, but author video-first decks separately from dense written memos. Written memos optimize for scanning at reading distance; narrated slides optimize for one visual focus per beat at video resolution.
- Give each slide generous breathing room and named structural regions (`NodeSpec.id` on cards, exhibits, charts, tables, and diagrams) so `zoom`, `revealChart`, `highlight`, and `draw` guide viewer attention progressively instead of animating print-density walls of text.
- Place any burned-in `"slot"` caption box as a direct child of a root `layer` (never inside a clipped, translucent, or transformed container) so camera `zoom` frames stay unobstructed and pin the HUD cleanly at resting screen coordinates.

### Package Entrypoints (`"f10-engine/video"`)

- In browsers or pure-JS pipelines, import from `"f10-engine/video"` (`"browser"` export -> `dist/video/index.js`). It exposes 13 browser-safe ES2023 runtime values (`storyboard`, `scene`, `beat`, `target`, `VIDEO_PRESETS`, `checkTextFills`, `TEXT_FILL_DIAGNOSTIC_CODES`, `isTextFillDiagnosticCode`, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, `isVideoAuditDiagnosticCode`, `formatVideoAuditText`, `formatSrt`, `formatVtt`) and 43 types, with zero `node:*`, DOM, or FFmpeg dependencies and lazy WASM initialization.
- In Node.js (`>=22.18.0`), import from `"f10-engine/video"` (`"node"`/`"default"` export -> `dist/node/video/index.js`). It re-exports all 13 browser values with exact `Object.is` parity and all 43 browser types, plus 6 Node runtime values (`checkVideo`, `renderVideo`, `VIDEO_ERROR_CODES`, `VideoError`, `isVideoError`, `isVideoErrorCode`) and 17 Node types (19 values / 60 types total), without eagerly initializing WASM on import.

### Slide-to-Storyboard Join Contract

- Assign a unique `PageSpec.id` to every animated slide and match each `scene.pageId` to that ID (`UNKNOWN_PAGE_ID` if absent).
- Attach a page-unique `NodeSpec.id` only to nodes targeted by storyboard actions (`references/primitives-and-layout.md`). Unused named nodes on referenced pages emit advisory `UNREFERENCED_TARGET` warnings.
- When targeting a `chart()` or `image()` leaf by `id`, pass `{ id }` alone and wrap it in an outer `box({ height, ... }, chart(spec, { id }))`. Never combine `BoxWrapperOptions` with `id` on `chart()` or `image()`, because that places `id` on the outer `box` and hides chart/image sub-targets.

## 2. Storyboard DSL, Defaults & Presets

Build storyboards with `storyboard(input)`, `scene(input)`, and `beat(input)`. Every builder validates plain objects, allowed own keys, and finite numbers upfront, throwing `F10Error("INVALID_VALUE", ..., { astPath? })` on malformed input and returning deep-frozen specs.

- `SceneTransitionInput`: Pass `"cut"`, `"fade"`, `{ type: "cut" }`, `{ type: "fade", durationSec? }`, or `{ type: "slide", direction: "left" | "right" | "up" | "down", durationSec? }`.
- `StoryboardDefaultsSpec`: Configure `beatPauseSec` (`0.35`), `sceneEndPauseSec` (`0.6`), `transitionDurationSec` (`0.35`), `dimOpacity` (`0.25`), `releaseDurationSec` (`0.25`), and `emphasisColor` (`"#0F766E"`).
- `targetDurationSec`: Set an optional whole-video duration budget in seconds (`DURATION_BUDGET_EXCEEDED` warning when exceeded).

### `VIDEO_PRESETS` (5 Presets)

| Preset          | Resolution  | FPS  |
| :-------------- | :---------- | :--- |
| `1080p`         | `1920x1080` | `30` |
| `720pDraft`     | `1280x720`  | `15` |
| `vertical1080p` | `1080x1920` | `30` |
| `square1080p`   | `1080x1080` | `30` |
| `portrait4x5`   | `1080x1350` | `30` |

```ts
import { beat, scene, storyboard, target } from "f10-engine/video";

export default storyboard({
  voice: { provider: "gemini", model: "gemini-3.8-flash-tts", voiceId: "Kore" },
  pronunciations: { ARR: "annual recurring revenue", YoY: "year over year" },
  captions: { mode: "slot", target: "caption-slot", fit: "fixed", maxLines: 2 },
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

## 3. Typed Target Selectors (`target` Namespace, 25 Methods)

Use the frozen `target` namespace (`Object.isFrozen(target) === true`) instead of string heuristics. Call `compiled.targets()` (`references/diagnostics-and-cli.md`) to inspect exact page IDs, node IDs, labels, and indices before writing selectors.

### Node & Chart Role (2)

- `target.node(id)`: Targets any named node on the scene's page.
- `target.chartRole(id, role)`: Targets a chart layer (`"chrome" | "data" | "mark"`).

### Chart Sub-Targets (16)

Every chart selector accepts an optional trailing `part?: ChartPart` (`"shape" | "stroke" | "connector" | "marker" | "arrowhead" | "leader" | "label" | "backdrop"`):

- Single, grouped & stacked bars: `target.bar(id, category, part?)`, `target.groupedBar(id, { category, series }, part?)`, `target.stackedSegment(id, { category, series }, part?)`, `target.stackCategory(id, category, part?)`, `target.bridgeStep(id, step, part?)`.
- Lines, areas, ranges & XY: `target.series(id, series, part?)`, `target.range(id, range, part?)`, `target.xyPoint(id, { series, point }, part?)`.
- Polar & treemaps: `target.slice(id, slice, part?)`, `target.donutCenter(id, part?)`, `target.tile(id, item | { group?, item }, part?)`, `target.treemapGroup(id, group, part?)`.
- Sankey & marks: `target.sankeyStage(id, stage, part?)`, `target.sankeyNode(id, nodeId | { nodeId } | { label }, part?)` (bare string lowers to `{ nodeId }`; raw JSON requires `{ nodeId } | { label }`), `target.sankeyLink(id, { sourceId, targetId }, part?)`, `target.mark(id, markIndex | { kind, index? } | { label, kind? }, part?)`.

### Table, List & Diagram Selectors (7)

- Tables & lists (4): `target.tableHeaderRow(id, row)`, `target.tableBodyRow(id, row)`, `target.tableColumn(id, column)`, `target.listItem(id, item)`.
- Diagrams (3): `target.diagramConnector(id, connector)`, `target.diagramBusBranch(id, connector, branch)`, `target.diagramConnectorLabel(id, { connector, branch?, label })`.
- Canonical sub-selectors: `DiagramConnectorSelector` accepts a 0-based `number` index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `DiagramLabelSelector` accepts a 0-based `number` index or `{ elementId }`. Legacy `{ by }` wrappers and conflicting key combinations throw `F10Error("INVALID_VALUE")`.

### `IndexOrName` Resolution Rules

- Pass a 0-based integer for positional selection; out-of-range indices emit `UNKNOWN_TARGET`.
- Pass a string for exact case-sensitive matching against `categories`, `series`, `firstCellText`, `headerText`, list item text, or bus `toAnchor`; zero matches emit `UNKNOWN_TARGET` and 2+ matches emit `AMBIGUOUS_TARGET`.
- On `groupedTreemap`, pass `{ group, item }` for numeric tile indices; omit `group` only when the string `item` label is unique across all groups.

## 4. Motion Vocabulary (7 Actions) & Transitions

### Scene-Entry Visibility & Entrance Rules

- Targets owned by any entrance action start hidden at scene entry until that entrance begins; untargeted nodes remain visible from frame 0.
- Give each target at most one entrance per scene (overlapping container and leaf entrances emit `DUPLICATE_ENTRANCE`).
- Schedule every attention action at or after its target's entrance start to avoid `ATTENTION_BEFORE_ENTRANCE`, and finish entrances before the beat end or transition start to avoid `ACTION_EXCEEDS_BEAT`.

### Entrances (4)

- `reveal`: Fades and translates (`from?: "none" | "up" | "down" | "left" | "right"`, `delaySec?`, `durationSec?` default `0.45`; fixed `12pt` travel when `from !== "none"`) on any target.
- `revealRows`: Staggered row entrance (`includeHeader?` default `false`, `staggerSec?` `0.06`, `delaySec?`, `durationSec?` `0.35`; fixed `8pt` travel, flat DFS item order on `list`) on a `table` or `list` node, table row, or `listItem`.
- `revealChart`: Polymorphic semantic chart entrance (`order?: "category" | "series"`, `staggerSec?`, `delaySec?`, `durationSec?`) across all 17 chart presets on a whole-chart `target.node(id)` or any of the 15 data sub-target kinds with `part` omitted (rejects `chartRole`, `mark`, explicit `part`, and non-chart nodes with `INCOMPATIBLE_ACTION_TARGET`). Keeps `chrome` (axes, gridlines, legends, Sankey headers) visible from frame 0 (compose `reveal(target.chartRole(id, "chrome"))` separately if needed).
  - `order?: RevealChartOrder` (`"category" | "series"`): Valid strictly on whole-chart `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, and `stackedHorizontalBars` (emits `INCOMPATIBLE_ACTION_TARGET` on all other presets or sub-targets).
  - Per-preset defaults `(durationSec, staggerSec)` & choreography:
    - Bars (`timelineBars`, `horizontalBars`, `groupedBars`, `groupedHorizontalBars`, `stackedTimelineBars`, `stackedHorizontalBars`): `(0.40, 0.06)` baseline scale (`scaleY`/`scaleX`) + late-faded value/total labels and backdrops (holding stacked totals/separators until the final series under `order: "series"`).
    - `varianceBridge`: `(0.45, 0.08)` staggered bridge steps with progressive connector stroke reveal followed by baseline bar growth and late-faded labels.
    - `multiScenarioLines`: `(0.55, 0.10)` arc-length `StrokeReveal` with `AlongStroke` markers and late-faded leaders/labels/backdrops.
    - `stackedArea`: `(0.60, 0.00)` synchronized plot-box left-to-right wipe across all series (including leading-zero series) + late-faded leaders/labels/backdrops.
    - `footballField`: `(0.40, 0.07)` center `scaleX` range bars, delayed uniform midpoint diamond pop-in, and late-faded labels/backdrops.
    - `scatter`, `bubble`: `(0.35, 0.08)` leaf-centered scale + fade on `marker` (`scatter`) or `shape` (`bubble`) + late-faded labels/backdrops.
    - `pie`, `donut`: `(0.35, 0.06)` center-scaled slices, delayed outside leader `StrokeReveal`, late-faded slice labels, and trailing `donutCenter` pop-in when present.
    - `treemap`, `groupedTreemap`: `(0.35, 0.05)` squarified visual `layoutOrder` reveal (`0.85 -> 1.0` center scale + fade on tiles; opacity-only fade on `treemapGroup` cards; `target.treemapGroup` expands into group + visual-order tiles).
    - `sankey`: `(0.30, 0.25)` sequential stage-by-stage `scaleY` + fade (gating shape, leader, backdrop, label) interleaved with eased left-to-right link wipes across `[stageEnd(src), stageStart(dst)]` (including skip-stage links); standalone `sankeyStage`/`sankeyNode`/`sankeyLink` sub-targets animate over `durationSec`.
  - Auto-late-fade overlay marks: Whole-chart `revealChart` automatically hides and late-fades any unowned `mark` overlays over `[max(tStart, maxEndSec - 0.4 * durationSec), maxEndSec]` without extending `maxEndSec`. Marks given an explicit entrance (`draw(target.mark(...))`, `reveal(target.mark(...))`, or `reveal(target.chartRole(id, "mark"))`) yield cleanly without `DUPLICATE_ENTRANCE`. Sub-target `revealChart` never auto-owns marks.
- `draw`: Polymorphic arc-length stroke reveal (`staggerSec?` default `0.1`, `delaySec?`, `durationSec?` default `0.55`) across `rule` nodes, `multiScenarioLines` charts/series (`part` omitted or `"stroke"`), stroke marks (`referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay`; `part` omitted or `"stroke"`), `callout` marks (`part` omitted or `"leader"`), and `diagram` nodes with connectors (`diagramConnector`, `diagramBusBranch`). Applies opinionated defaults (`LateFade` arrowheads, `AlongStroke` line markers, `Sequential` strokes, `PerSubpath` bus fan-out); reveals `callout` markers immediately on `p > 0` with late-faded backdrop/label; auto-fades attached diagram connector labels unless given explicit entrances.

### Attention (2)

- `highlight`: Dims peer siblings to `dimOpacity` (`0.25`) while spotlighting a `chart` sub-target (preserving crisp `chrome`), `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `listItem`, `diagramConnector`, or `diagramBusBranch` (`dimOpacity?`, `until?`, `delaySec?`; fixed `0.2s` ramp-in and storyboard `defaults.releaseDurationSec`).
- `emphasisBox`: Draws a static post-page highlight frame (`strokeColor?`, `strokeWidth?`, `padding?`, `radius?`, `until?`, `delaySec?`; fixed `0.2s` ramp-in and storyboard `defaults.releaseDurationSec`). Pass exactly one of `target` or explicit `rect` (throws `F10Error("INVALID_VALUE")` otherwise).

### Camera (1)

- `zoom`: Smoothly frames a single slide region in vector camera space (`target?: target.node(id)` or explicit in-page `rect?`, mutually exclusive; `paddingPt?` default `24` [set `0` for exact framing], `maxZoom?` default `3.5` in `(1, 64]`, `until?: "nextBeat" | "sceneEnd"` default `"nextBeat"`, `delaySec?` default `0`, `durationSec?` default `0.6`; releases over storyboard `defaults.releaseDurationSec` `0.25s`).
  - Target rules: Accept strictly named node targets (`target.node(id)` with positive area) or explicit in-page `rect` (`x >= 0`, `y >= 0`, within page bounds). Non-node selectors (bars, rows, chart roles, connector labels), zero-area nodes, and out-of-page rects emit `INCOMPATIBLE_ACTION_TARGET`. Allow at most one `zoom` per beat and never target a reserved caption slot (`CONFLICTING_ACTION`).
  - Caption-safe framing & HUD pinning: On `"slot"` scenes, `zoom` automatically frames the padded subject inside the unobstructed vertical safe band above a bottom caption slot or below a top caption slot (when at least 25% of page height remains), pins the caption slot on Pass 2 at resting screen coordinates across every zoomed frame (including silent beats and outgoing zoomed transitions), and preserves static-hold deduplication.
  - Root-`layer` slot contract: Author pinned `"slot"` boxes as direct children of a root `layer` (every ancestor must have `clip: false`, `opacity: 1`, and no opacity, transform, or `textFill` overrides; violating ancestors fail raster validation with `INVALID_FRAME_STATE`).
  - Piecewise continuous choreography: Consecutive `zoom` beats (`until: "nextBeat"` with `delaySec: 0`, or `until: "sceneEnd"` followed by another `zoom`) pan and zoom directly `A -> B` with zero zoom-out bounce. A delayed beat (`delaySec > 0`) during a release transitions smoothly from the mid-release pose, and zooming to a full-page rect (`zoom === 1`) eases back to the resting view.

### Spotlight `until` & Zero-Flash Cross-Fades

- Set `until: "nextBeat"` (default) to release smoothly over `defaults.releaseDurationSec` (`0.25s`) at the start of the next beat, or `until: "sceneEnd"` to hold until the scene ends.
- For consecutive `highlight` spotlights on the same chart, table, list, or diagram, pair `until: "nextBeat"` on beat `N` with `delaySec: 0` on beat `N + 1`. The solver couples the incoming ramp-in to the outgoing release so peers never flash to full opacity between beats.

### Cross-Page Transitions

- Transitions (`fade`, `slide`) consume the final beat's `pauseAfter`, so ensure `pauseAfter >= transitionDurationSec` (`0.6s >= 0.35s` by default; shorter pauses fail with `INVALID_TRANSITION_DURATION`).
- The final scene always resolves to `cut`. On `"slot"` scenes, transition endpoints automatically apply the empty/silent slot override (`{ text: "", fit: "hug" }`, `opacity: 0`, or `{ text: "", fit: "fixed" }`), and scenes ending zoomed (`effect: "zoom"`, `until: "sceneEnd"`) preserve camera framing (with the pinned silent caption slot) across outgoing `fade` and `slide` transitions while final-beat `until: "nextBeat"` zooms release cleanly before the transition begins.

## 5. Voice-Over, TTS Providers, Cache & Audio Mastering

### Pronunciations & `say` Escape Hatch

- Put compact visual notation in `beat.caption` and expand acronyms via storyboard-level `pronunciations` (single longest-first pass with ASCII word boundaries on word-character edges).
- When a beat needs phrasing that diverges from `pronunciations`, set `beat.say`. Setting `say` acts as a verbatim whitespace-normalized escape hatch and skips `pronunciations` expansion.

### `VoiceSpec` Providers (4)

| Provider      | Default model            | Env API key          | Notes                                                  |
| :------------ | :----------------------- | :------------------- | :----------------------------------------------------- |
| `gemini`      | `gemini-3.8-flash-tts`   | `GEMINI_API_KEY`     | `voiceId`, optional `speed`, `style`, `languageCode`   |
| `elevenlabs`  | `eleven_multilingual_v2` | `ELEVENLABS_API_KEY` | `voiceId`, optional `speed`, `continuity`              |
| `openai`      | `gpt-4o-mini-tts`        | `OPENAI_API_KEY`     | `voiceId`, optional `speed`, `baseUrl`, `instructions` |
| `prerecorded` | none                     | none                 | Loads `.wav` from disk on every run                    |

- For `openai` with a custom `baseUrl` (default `"https://api.openai.com/v1"`), `OPENAI_API_KEY` is never auto-forwarded to loopback or plaintext `http:` hosts. Pass explicit `ttsOptions.apiKey` when a local server requires authentication.
- For `prerecorded`, resolve each beat from `beat.audioFile` (relative to `baseDir`) or `<baseDir>/<voice.baseDir ?? ".">/<beatKey>.wav`, where `beatKey` is `beat.id` or `scene-<sceneIndex>.beat-<beatIndex>`.

### Cache, Offline/Estimate Modes & Mastering

- Synthesized audio commits atomically to `.f10-cache/tts/` (override via `cacheDir` / `--cache-dir`) keyed by SHA-256 of provider, model, voice settings, spoken text, continuity text, and trim profile.
- Use `--offline` (`offline: true`) in CI to fail fast on any uncached beat (`TTS_CACHE_MISS`) with zero network requests.
- Use `--estimate` (`estimate: true`) for keyless dry runs (`150` Latin WPM / `250` CJK CPM) and silent-audio draft renders. Never combine `--offline` and `--estimate`.
- Pass `trim?: boolean` (default `true`; non-boolean throws `F10Error("INVALID_VALUE")`) on `checkVideo()` / `renderVideo()` to enable built-in breath-preserving silence trim (`-42 dBFS`, `35ms`/`50ms` pads) and capped RMS leveling (`-20 dBFS`, max `+4 dB`; opt in for `prerecorded` with `trimPrerecorded: true`).
- During `renderVideo()`, narration audio assembles to exact CFR duration and masters stereo 48 kHz WAV via FFmpeg pan-before-2-pass `loudnorm` to `-16 LUFS` (`-1.5 dBTP`, `11 LU`). Silent or `--estimate` runs emit exact-length silent stereo (`normalizationType: "silent"`).

## 6. Author-Owned Caption Slots, `checkTextFills()` & `.srt`/`.vtt` Sidecars

### Storyboard Caption Modes (`"sidecar"` Default, `"slot"`, `"none"`)

- Choose one of 3 `StoryboardCaptionMode` values on `storyboard.captions.mode` or per-scene `scene.captions.mode`:
  - `"sidecar"` (default when `captions.mode` is omitted): Emits zero caption overrides while exporting `.srt`/`.vtt` sidecar cues.
  - `"slot"`: Drives an author-owned `box -> text` node on the slide via dynamic `TextFill` overrides AND exports `.srt`/`.vtt` sidecar cues.
  - `"none"`: Suppresses both burned-in slot overrides and sidecar cues.
- Author a caption slot in `slides.ts` as a named `box({ id: "caption-slot", ... }, text("captionStyle", "", { align }))` whose sole child is a `text` node:
  - The `box` owns safe-zone geometry (`width`/`height`/`padding`/`fill`/`stroke`/`radius`/`clip`/`align`/`valign`), and its child `text` owns typography (`textStyle`, `align`) validated in Pass 1–2 by `f10 check`. When pairing `"slot"` captions with `effect: "zoom"`, mount the caption slot directly under a root `layer` (unclipped, opaque, untransformed ancestors) so Pass-2 HUD pinning succeeds cleanly.
  - Configure `"slot"` options on `storyboard.captions` or per-scene `scene.captions`:
    - `target` (required effectively on every `"slot"` scene): Node ID of the `box -> text` slot (`UNKNOWN_TARGET` if absent; `INCOMPATIBLE_ACTION_TARGET` if not a `box -> text` node). Both the slot ID and any named child `text` ID are marked referenced (no `UNREFERENCED_TARGET`) and reserved (storyboard actions targeting either emit `CONFLICTING_ACTION`).
    - `fit?: "fixed" | "hug"` (default `"fixed"`):
      - `"fixed"`: Paints the `box` at its Pass 3 `outer_rect` and places text inside `inner_rect` with bit-for-bit Pass 3 parity. Use `hideWhenEmpty?: boolean` (default `false`) to hide the box (`opacity: 0`) on silent beats and transitions, or leave `false` to keep the empty bar painted.
      - `"hug"`: Treats Pass 3 `outer_rect`/`inner_rect` as the maximum safe zone; non-empty cues shrink the box surface (`fill`/`stroke`/`radius`/`clip`) to `(alloc + insets)` clamped to `outer_rect` and anchored via `(box.align, box.valign)` (covering centered Shorts pills, left-anchored lower-thirds, and dynamic-height full-width bars); empty cues (`""`) paint zero pixels on silent beats and transitions. Explicit `hideWhenEmpty: false` paired with `fit: "hug"` throws `F10Error("INVALID_VALUE")`.
    - `maxLines?: number` (default `2`, inheriting `scene ?? storyboard ?? 2`): Advisory line-count ceiling (`CAPTION_LINE_LIMIT_EXCEEDED` warning). Physical box overflow emits hard `CAPTION_OVERFLOW` (`severity: "error"`), blocking `renderVideo()`.
  - Strict validation: Setting slot-only fields (`target`, `fit`, `hideWhenEmpty`, `maxLines`) when `mode` is `"sidecar"`, `"none"`, or omitted on `StoryboardCaptionsSpec` (or omitted on `SceneCaptionsSpec` when storyboard `mode !== "slot"`) throws `F10Error("INVALID_VALUE")`.
- Format sidecars programmatically via `formatSrt(cues: readonly CaptionCue[], options?)` and `formatVtt(cues: readonly CaptionCue[], options?)` (consuming `checkResult.captionCues`; rejects non-array input with `F10Error("INVALID_VALUE")`; default `maxCharsPerLine: 42`, minimum `10`, Latin/CJK display-width wrapping, monotonic millisecond clamping, VTT `&`/`<`/`>` escaping), or write them atomically via `srtPath`/`vttPath` (`--srt`/`--vtt` on `f10 video render`).

### Hermetic Slot Check (`checkTextFills()`)

- `checkTextFills(compiled: CompiledDocument, request: TextFillCheckRequest): TextFillCheckReport`: Hermetically checks dynamic `TextFill` entries (`{ id?, page, target, text, maxLines? }`, top-level optional `maxLines`; `undefined` disables line-limit warnings) against `box -> text` slots using exact Pass 3 typography and `Pt` overflow rules (`TEXT_FILL_DIAGNOSTIC_CODES`: `MISSING_GLYPH` error, `OVERFLOW` error, `LINE_LIMIT_EXCEEDED` warning; guard: `isTextFillDiagnosticCode`). Works unconditionally even when `hasRasterSupport() === false`.

## 7. Audit & Render Workflow, Diagnostics & Errors

### Node API & CLI Workflow

1. Audit spatial layout, captions, audio or estimates, and CFR timeline without FFmpeg:
   - Programmatic: `await checkVideo(documentOrCompiled, storyboard, options?)` accepts `DocumentInput | CompiledDocument` (reuses a caller-owned `CompiledDocument` without disposing it, rejecting `fonts`/`images` options in that case). Populates `captionCues?: readonly CaptionCue[]` directly consumable by `formatSrt()` / `formatVtt()`, and formats reports via `formatVideoAuditText(result.videoReport)`.
   - CLI: `f10 video check <slides> <storyboard> [-f text|json] [--preset <name>] [--width <px>] [--height <px>] [--fps <n>] [--cache-dir <dir>] [--offline | --estimate] [--concurrency <n>]` plus standard `--font`/`--font-dir`/`--no-bundled-fonts`/`--base-dir` flags. Accepts `-` stdin on at most one input.
   - Resolve every spatial, caption, and temporal hard error until `result.hasErrors === false` (exit `0`).
2. Render portable BT.709 H.264/AAC CFR `.mp4` (`+faststart`) and optional atomic `.srt`/`.vtt` sidecars:
   - Programmatic: `await renderVideo(documentInput, storyboard, options)` requires a raw `DocumentSpec` or `BuiltDocument` and rejects `CompiledDocument` with `F10Error("INVALID_VALUE")` so worker threads (`workers` default `4`, `maxInFlight` default `8`) can reconstruct identical compiled documents. Runs a single-pass pre-TTS static storyboard and `checkTextFills()` gate before audio resolution, throwing `VideoError("VIDEO_RENDER_BLOCKED")` with zero TTS or FFmpeg calls on spatial, static storyboard, or caption-overflow errors.
   - CLI: `f10 video render <slides> <storyboard> -o <path> [--draft] [--workers <n>] [--max-in-flight <n>] [--srt <path>] [--vtt <path>] [--ffmpeg <path>] [-q|--quiet] [-f text|json]` plus all `video check` flags. Rejects `-` on `-o`, `--srt`, and `--vtt`; resolves FFmpeg via `--ffmpeg`, `F10_FFMPEG_PATH`, or `"ffmpeg"`.
   - CLI draft previews: Pass `--draft` to downscale preset dimensions (`<= 720px` short edge, `<= 15fps`) and switch FFmpeg to ultrafast CRF 23.
   - Programmatic draft previews: Call `renderVideo(..., { quality: "draft" })` to default an omitted `video` to `"720pDraft"` and switch FFmpeg to ultrafast CRF 23 (or pass explicit `video` dimensions).
   - Final render: Omit `--draft` or use `quality: "final"` once pacing and captions pass review.

### 21 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (14, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing & captions: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`, `CAPTION_MISSING_GLYPH`, `CAPTION_OVERFLOW`.
- **Advisory warnings (7, non-blocking, CLI exit `0`):**
  - Targets & captions: `UNREFERENCED_TARGET`, `CAPTION_LINE_LIMIT_EXCEEDED`.
  - Pacing & timing: `HIGH_SPEECH_PACE` (default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`.

### 12 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional own context properties (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`, `workerId`, `checkResult`), keeping core `ERROR_CODES` (`46`) separate (`references/diagnostics-and-cli.md`):

- Audio & TTS (exit `2`): `INVALID_WAV`, `TTS_AUTH_MISSING`, `TTS_REQUEST_FAILED`, `TTS_TIMEOUT`, `TTS_INVALID_RESPONSE`, `AUDIO_FILE_NOT_FOUND`.
- Cache (exit `2`): `TTS_CACHE_MISS`, `TTS_CACHE_CORRUPT`.
- FFmpeg & worker pool (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`.
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches the pre-flight `checkResult`).
