# Structured Video and Storyboards Reference

Author audio-driven narrated MP4 briefings and `.srt`/`.vtt` sidecars from `f10` slide decks using `"f10-engine/video"` and the `f10 video` CLI.

## 1. Mental Model, Entrypoints & Target Join

Keep layout and motion separate: author fixed-page slides as a canonical `DocumentSpec` and pair them with a declarative `StoryboardSpec` free of hardcoded timestamps. Beat audio durations drive constant-frame-rate (CFR) frame timing deterministically.

### Package Entrypoints (`"f10-engine/video"`)

- In browsers or pure-JS pipelines, import from `"f10-engine/video"` (`"browser"` export -> `dist/video/index.js`). It provides 45 pure ES2023 runtime values and 46 types with zero `node:*`, DOM, FFmpeg, or WASM imports.
- In Node.js (`>=22.18.0`), import from `"f10-engine/video"` (`"node"`/`"default"` export -> `dist/node/video/index.js`). It re-exports all 45 browser values with exact `Object.is` parity and all 46 types, plus `VideoError`, WAV DSP, TTS adapters, audio caching, FFmpeg mastering, `checkVideo()`, and `renderVideo()`, initializing WASM lazily on first runtime call.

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

| Preset          | Resolution  | FPS  | Default caption mode |
| :-------------- | :---------- | :--- | :------------------- |
| `1080p`         | `1920x1080` | `30` | `outerBar`           |
| `720pDraft`     | `1280x720`  | `15` | `outerBar`           |
| `vertical1080p` | `1080x1920` | `30` | `safeZone`           |
| `square1080p`   | `1080x1080` | `30` | `outerBar`           |
| `portrait4x5`   | `1080x1350` | `30` | `outerBar`           |

```ts
import { barTarget, beat, markTarget, nodeTarget, scene, storyboard } from "f10-engine/video";

export default storyboard({
  voice: { provider: "gemini", model: "gemini-3.8-flash-tts", voiceId: "Kore" },
  pronunciations: { ARR: "annual recurring revenue", YoY: "year over year" },
  captions: { mode: "outerBar", maxLines: 2 },
  targetDurationSec: 30,
  scenes: [
    scene({
      pageId: "revenue",
      transition: { type: "slide", direction: "left" },
      beats: [
        beat({
          id: "rev-grow",
          caption: "FY26E ARR rises 28% YoY to $420M.",
          actions: [{ effect: "growBars", target: nodeTarget("rev-chart") }],
        }),
        beat({
          id: "rev-focus",
          caption: "FY26E adds $92M on enterprise deals.",
          say: "Fiscal year twenty-six adds ninety-two million dollars from enterprise deals.",
          actions: [
            {
              effect: "drawLine",
              target: markTarget("rev-chart", { kind: "growthArrow", index: 0 }),
            },
            { effect: "highlight", target: barTarget("rev-chart", "FY26E"), until: "sceneEnd" },
          ],
        }),
      ],
    }),
  ],
});
```

## 3. Typed Target Selectors (25 Builders)

Use the 25 typed selector builders instead of string heuristics. Call `compiled.targets()` (`references/diagnostics-and-cli.md`) to inspect exact page IDs, node IDs, labels, and indices before writing selectors.

### Node & Chart Role (2)

- `nodeTarget(id)`: Targets any named node on the scene's page.
- `chartRoleTarget(id, role)`: Targets a chart layer (`"chrome" | "data" | "mark"`).

### Chart Sub-Targets (16)

Every chart builder accepts an optional trailing `part?: ChartPart` (`"shape" | "stroke" | "connector" | "marker" | "arrowhead" | "leader" | "label" | "backdrop"`):

- Single, grouped & stacked bars: `barTarget(id, category, part?)`, `groupedBarTarget(id, { category, series }, part?)`, `stackedSegmentTarget(id, { category, series }, part?)`, `stackCategoryTarget(id, category, part?)`, `bridgeStepTarget(id, step, part?)`.
- Lines, areas, ranges & XY: `seriesTarget(id, series, part?)`, `rangeTarget(id, range, part?)`, `xyPointTarget(id, { series, point }, part?)`.
- Polar & treemaps: `sliceTarget(id, slice, part?)`, `donutCenterTarget(id, part?)`, `tileTarget(id, item | { group?, item }, part?)`, `treemapGroupTarget(id, group, part?)`.
- Sankey & marks: `sankeyStageTarget(id, stage, part?)`, `sankeyNodeTarget(id, nodeId | { nodeId } | { label }, part?)`, `sankeyLinkTarget(id, { sourceId, targetId }, part?)`, `markTarget(id, markIndex | { kind, index } | { kind } | { label, kind? }, part?)`.

### Table, List & Diagram Selectors (7)

- Tables & lists (4): `tableHeaderRowTarget(id, row)`, `tableBodyRowTarget(id, row)`, `tableColumnTarget(id, column)`, `listItemTarget(id, item)`.
- Diagrams (3): `diagramConnectorTarget(id, connector)`, `diagramBusBranchTarget(id, connector, branch)`, `diagramConnectorLabelTarget(id, { connector, branch?, label })`.
- Diagram selector shorthands: `connector` accepts a 0-based index, `{ fromAnchor, toAnchor }` (edge), or `{ fromAnchor }` (bus); `label` accepts a 0-based index or `{ elementId }`.

### `IndexOrName` Resolution Rules

- Pass a 0-based integer for positional selection; out-of-range indices emit `UNKNOWN_TARGET`.
- Pass a string for exact case-sensitive matching against `categories`, `series`, `firstCellText`, `headerText`, list item text, or bus `toAnchor`; zero matches emit `UNKNOWN_TARGET` and 2+ matches emit `AMBIGUOUS_TARGET`.
- On `groupedTreemap`, pass `{ group, item }` for numeric tile indices; omit `group` only when the string `item` label is unique across all groups.

## 4. Motion Vocabulary (14 Actions) & Transitions

### Scene-Entry Visibility & Entrance Rules

- Targets owned by any entrance action start hidden at scene entry until that entrance begins; untargeted nodes remain visible from frame 0.
- Give each target at most one entrance per scene (overlapping container and leaf entrances emit `DUPLICATE_ENTRANCE`).
- Schedule every attention action at or after its target's entrance start to avoid `ATTENTION_BEFORE_ENTRANCE`, and finish entrances and pulses before the beat end or transition start to avoid `ACTION_EXCEEDS_BEAT`.

### Entrances (9)

- `reveal`: Fades and translates (`from: "none" | "up" | "down" | "left" | "right"`, `distancePt` default `12`, `durationSec` default `0.45`) on any target.
- `popIn`: Scales with overshoot (`fromScale` `0.85`, `overshoot` `1.04`, `durationSec` `0.4`) on any target.
- `wipe`: Directional clip reveal (`direction: "leftToRight" | "rightToLeft" | "topToBottom" | "bottomToTop"`, `durationSec` `0.5`) on any target.
- `typewriter`: Logical BiDi-safe reveal (`unit: "char" | "word" | "line"`, `cursor?: boolean | TextCursor`) on a `text` node, `listItem`, or `diagramConnectorLabel` whose `elementId` resolves to `text`. Omit `durationSec` to auto-sync with the beat's speech duration.
- `growBars`: Staggered bar growth (`order: "category" | "series"`, `staggerSec` `0.06`, `durationSec` `0.4`) on the 6 bar presets (`timelineBars`, `groupedBars`, `stackedTimelineBars`, `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars`) or a bar, segment, or series sub-target without explicit `part`.
- `stepBridge`: Staggered bridge steps (`staggerSec` `0.08`, `durationSec` `0.45`) on a `varianceBridge` node or `bridgeStep` target without explicit `part`.
- `drawLine`: Arc-length stroke reveal (`mode`, `arrowhead`, `markers`, `staggerSec` `0.12`, `durationSec` `0.65`) on a `rule` node, `multiScenarioLines` chart or series (`part` omitted or `"stroke"`), stroke mark (`referenceLine`, `categoryLine`, `growthArrow`, `lineOverlay`; `part` omitted or `"stroke"`), or `callout` mark (`part` omitted or `"leader"`).
- `drawConnector`: Staggered connector draw (`mode`, `arrowhead`, `includeLabels` default `true`, `staggerSec` `0.08`, `durationSec` `0.55`) on a `diagram` node with connectors, `diagramConnector`, or `diagramBusBranch`. Attached connector labels fade in automatically unless given explicit entrances.
- `revealRows`: Staggered row entrance (`includeHeader` default `false`, `groupSubtrees` default `false`, `distancePt` `8`, `staggerSec` `0.06`, `durationSec` `0.35`) on a `table` or `list` node, table row, or `listItem`.

### Attention (4) & Continuous Media (1)

- `highlight`: Dims peer siblings to `dimOpacity` (`0.25`) while spotlighting a `chart` sub-target (preserving crisp `chrome`), table row or column, `listItem`, `diagramConnector`, or `diagramBusBranch`.
- `focusRow`: Spotlights a `tableBodyRow`, `tableHeaderRow`, or `listItem` using the same dim and release envelope as `highlight`.
- `emphasisBox`: Draws a post-page highlight frame (`strokeColor`, `strokeWidth`, `strokeStyle`, `fillColor`, `padding`, `radius`, `pulse`, `until`). Pass exactly one of `target` or explicit `rect` (throws `F10Error("INVALID_VALUE")` otherwise).
- `pulse`: Applies a scale or rotation accent (`scale` `1.06`, `rotateDeg`, `count`, `durationSec` `0.45`) on any target.
- `kenBurns`: Animates smooth pan and zoom (`fromScale` `1.0`, `toScale` `1.06`, `fromPanX`/`toPanX`, `fromPanY`/`toPanY`) strictly on an `image` node; omit `durationSec` to span to scene end (transition start). Never overlap two `kenBurns` windows on the same image (`CONFLICTING_ACTION`).

### Spotlight `until` & Zero-Flash Cross-Fades

- Set `until: "nextBeat"` (default) to release smoothly over `releaseDurationSec` (`0.25s`) at the start of the next beat, or `until: "sceneEnd"` to hold until the scene ends.
- For consecutive `highlight` or `focusRow` spotlights on the same chart, table, list, or diagram, pair `until: "nextBeat"` on beat `N` with `delaySec: 0` on beat `N + 1`. The solver couples the incoming ramp-in to the outgoing release so peers never flash to full opacity between beats.

### Cross-Page Transitions

- Transitions (`fade`, `slide`) consume the final beat's `pauseAfter`, so ensure `pauseAfter >= transitionDurationSec` (`0.6s >= 0.35s` by default; shorter pauses fail with `INVALID_TRANSITION_DURATION`).
- The final scene always resolves to `cut`. Keep `outerBar` vs non-`outerBar` caption modes consistent across non-cut transitions to avoid `TRANSITION_CAPTION_MODE_MISMATCH`.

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
- Synthesized clips run through pure-TS breath-preserving silence trim (`-42 dBFS`, `35ms`/`50ms` pads) and capped RMS leveling (`-20 dBFS`, max `+4 dB`; opt in for `prerecorded` with `trimPrerecorded: true`).
- During `renderVideo()`, `masterNarrationAudio()` assembles exact-length CFR audio and masters stereo 48 kHz WAV via FFmpeg pan-before-2-pass `loudnorm` to `-16 LUFS` (`-1.5 dBTP`, `11 LU`). Silent or `--estimate` runs emit exact-length silent stereo (`normalizationType: "silent"`).

## 6. Captions & `.srt`/`.vtt` Sidecars

- Choose one of 4 `StoryboardCaptionMode` values on `storyboard.captions.mode` or per-scene `scene.captions.mode`:
  - `"outerBar"`: Reserves a bottom caption bar and `contain`-scales the slide viewport with `Page.fill`-matched mattes.
  - `"safeZone"`: Renders a backdrop pill inside safe margins over the slide.
  - `"sidecar"`: Disables burned-in captions while exporting `.srt`/`.vtt` cues.
  - `"none"`: Suppresses both burned-in captions and sidecar cues.
- When `captions.mode` is omitted, `resolveDefaultCaptionMode(video)` chooses `"safeZone"` when `heightPx * 2 >= widthPx * 3` (tall vertical canvases) and `"outerBar"` otherwise.
- Burned-in captions shape hermetically via `parley` against the compiled document's `FontSet` (`defaultTheme` body stack by default) with `min(W, H) / 540` reference scaling so 720p draft and 1080p final wrap identically.
- Export sidecars programmatically via `extractCaptionCues(timeline)`, `formatSrt(input, options?)`, and `formatVtt(input, options?)` (default `maxCharsPerLine: 42`, minimum `10`, Latin/CJK display-width wrapping, monotonic millisecond clamping, VTT `&`/`<`/`>` escaping), or via `--srt <path>` and `--vtt <path>` on `f10 video render`.

## 7. Audit & Render Workflow, Diagnostics & Errors

### Node API & CLI Workflow

1. Audit spatial layout, captions, audio or estimates, and CFR timeline without FFmpeg:
   - Programmatic: `await checkVideo(documentOrCompiled, storyboard, options?)` accepts `DocumentInput | CompiledDocument` (reuses a caller-owned `CompiledDocument` without disposing it, rejecting `fonts`/`images` options in that case).
   - CLI: `f10 video check <slides> <storyboard> [-f text|json] [--preset <name>] [--width <px>] [--height <px>] [--fps <n>] [--cache-dir <dir>] [--offline | --estimate] [--concurrency <n>]` plus standard `--font`/`--font-dir`/`--no-bundled-fonts`/`--base-dir` flags. Accepts `-` stdin on at most one input.
   - Resolve every spatial, caption, and temporal hard error until `result.hasErrors === false` (exit `0`).
2. Render portable BT.709 H.264/AAC CFR `.mp4` (`+faststart`) and optional atomic `.srt`/`.vtt` sidecars:
   - Programmatic: `await renderVideo(documentInput, storyboard, options)` requires a raw `DocumentSpec` or `BuiltDocument` and rejects `CompiledDocument` with `F10Error("INVALID_VALUE")` so worker threads (`DEFAULT_RASTER_WORKERS = 4`, `DEFAULT_MAX_IN_FLIGHT = 8`) can reconstruct identical compiled documents.
   - CLI: `f10 video render <slides> <storyboard> -o <path> [--draft] [--workers <n>] [--max-in-flight <n>] [--srt <path>] [--vtt <path>] [--ffmpeg <path>] [-q|--quiet] [-f text|json]` plus all `video check` flags. Rejects `-` on `-o`, `--srt`, and `--vtt`; resolves FFmpeg via `--ffmpeg`, `F10_FFMPEG_PATH`, or `"ffmpeg"`.
   - CLI draft previews: Pass `--draft` to automatically downscale preset dimensions via `deriveDraftVideoConfig` (`<= 720px` short edge, `<= 15fps`) and switch FFmpeg to ultrafast CRF 23.
   - Programmatic draft previews: Call `renderVideo(..., { quality: "draft" })` to default an omitted `video` to `"720pDraft"` and switch FFmpeg to ultrafast CRF 23. When downscaling an explicit non-16:9 `VideoConfig`, pass `video: deriveDraftVideoConfig(video)`.
   - Final render: Omit `--draft` or use `quality: "final"` once pacing and captions pass review.

### 22 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (13, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing & glyphs: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`, `CAPTION_MISSING_GLYPH`.
- **Advisory warnings (9, non-blocking, CLI exit `0`):**
  - Targets & captions: `UNREFERENCED_TARGET`, `CAPTION_LINE_LIMIT_EXCEEDED`, `CAPTION_OVERFLOW`.
  - Pacing & timing: `HIGH_SPEECH_PACE` (default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`, `TRANSITION_CAPTION_MODE_MISMATCH`.

### 12 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional own context properties (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`, `workerId`, `checkResult`), keeping core `ERROR_CODES` (`47`) separate (`references/diagnostics-and-cli.md`):

- Audio & TTS (exit `2`): `INVALID_WAV`, `TTS_AUTH_MISSING`, `TTS_REQUEST_FAILED`, `TTS_TIMEOUT`, `TTS_INVALID_RESPONSE`, `AUDIO_FILE_NOT_FOUND`.
- Cache (exit `2`): `TTS_CACHE_MISS`, `TTS_CACHE_CORRUPT`.
- FFmpeg & worker pool (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`.
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches the pre-flight `checkResult`).
