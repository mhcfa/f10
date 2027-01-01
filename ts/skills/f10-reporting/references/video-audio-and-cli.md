# Video Audio, Captions, and CLI Reference

Beat `.wav` audio preparation and mastering, background music (`StoryboardMusicSpec`), sidecar `.srt`/`.vtt` captions, `checkVideo()`/`renderVideo()`, `f10 video` CLI, 20 `VIDEO_AUDIT_DIAGNOSTIC_CODES`, and 7 `VIDEO_ERROR_CODES`. Inspect full Node video signatures in `node_modules/f10-engine/dist/node/video/*.d.ts`. For storyboard DSL, canvas presets, and `target.*` selectors, see `references/video-storyboards.md`; for motion actions, camera `zoom`, and `morph`, see `references/video-motion.md`.

## 1. Beat Audio, External WAV Prep & Background Music

`"f10-engine/video"` performs zero network I/O, TTS synthesis, or disk caching. Acquire or synthesize per-beat `.wav` narration clips outside `f10` (matching the explicit asset boundary of `assetFile` and `storyboard.music`) and reference them via `beat.audioFile`, or author silent/music-backed beats with `beat.durationSec`.

### Per-Beat `.wav` Loading, Prep & Mastering

- **Per-beat `.wav` loading (`beat.audioFile`):**
  - Paths resolve relative to `baseDir` (`dirname(storyboard)` in CLI, `process.cwd()` for stdin/default). Missing paths, directories, and non-regular files throw `VideoError("AUDIO_FILE_NOT_FOUND")` carrying `beatKey`.
  - Validated via pure-TS RIFF/WAVE parsing (PCM 16/24/32-bit or IEEE float32, 1 or 2 channels, `8_000..=192_000 Hz`; rejects corrupt headers, streaming sentinels, and non-finite float32 samples with `VideoError("INVALID_WAV")` carrying `beatKey`). Repeated `audioFile` paths within one storyboard deduplicate disk reads and parses deterministically.
  - Beat WAV bytes pass through WYSIWYG without silence trimming, per-clip RMS leveling, or intermediate PCM16 re-encoding.
- **Preparing external clips:**
  - Convert `.mp3`/`.m4a` or wrap raw headerless PCM into `.wav` before passing to `beat.audioFile` (`f10` passes WAV audio WYSIWYG without silence trimming):
  ```bash
  # Convert MP3/M4A to WAV
  ffmpeg -y -i raw.mp3 audio/beat-01.wav
  # Wrap raw signed 16-bit PCM into WAV
  ffmpeg -y -f s16le -ar <rate> -ac <ch> -i raw.pcm audio/beat-01.wav
  ```
- **Narration mastering:**
  - Assembles beat clips onto the solved CFR frame grid (`0.000 ms` drift), keeping internal pre-resampled and assembled voice scratch files in IEEE float32 (`pcm_f32le`) into 2-pass `-16 LUFS` (`-1.5 dBTP`, `11 LU`) mastering and quantizing once to 48 kHz 16-bit stereo WAV. Voiceless timelines without music emit silent stereo with `normalizationType: "silent"`.

### Background Music (`StoryboardMusicSpec` & Mixing)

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

- **Runtime mixing:** FFmpeg decodes `.wav`/`.mp3`/`.flac`/`.m4a`, slices `startOffsetSec`, loops with a `50ms` crossfade (`loop: false` trims), and levels voice and music buses independently to `-16 LUFS` (`-1.5 dBTP` cap via 4x-oversampled `alimiter`).
- **Ducking:** Inter-beat pauses merge via `duckHoldSec` while silent `beat.durationSec` beats stay unducked; on voiceless timelines, active music renders unducked at `~ -16 + volumeDb` LUFS (`-22 LUFS` default).

## 2. Sidecar Captions (`.srt` / `.vtt`)

- Captions are sidecar-only (no burned-in caption gutters): every beat with non-empty `beat.caption` emits a `CaptionCue` whose `endSec` clamps to the outgoing transition start when duration remains positive; omitting `beat.caption` emits no cue.
- `formatSrt(cues, options?)` and `formatVtt(cues, options?)` consume `checkResult.captionCues` and reject non-arrays with `INVALID_VALUE`. Both default `maxCharsPerLine` to `42` (min `10`) with Latin/CJK wrapping, monotonic ms clamping, VTT `&`/`<`/`>` escaping, and safe `cue.id`; empty cues return `""` and `"WEBVTT\n"`.
- Write sidecars atomically during render via `srtPath`/`vttPath` or CLI `--srt`/`--vtt`.

## 3. Node API & `f10 video` CLI

### Shared Preflight & `BuiltDocument` Hydration

- **Hydration & conflicts:** Both `checkVideo()` and `renderVideo()` apply the same `BuiltDocument` hydration (`baseDir ?? process.cwd()`) and `options.images`/`options.fonts` conflict checks as Node `compile()` (`references/themes-assets-and-runtime.md` Section 3).
- **Pre-audio-I/O gating:** Both run spatial and static storyboard validation (including raw duplicate `beat.id`/`beatKey` collisions and invalid draft canvas dimensions) before any external audio file I/O (`storyboard.music` readability and `beat.audioFile` loading). When spatial or static errors exist, external audio I/O is skipped, both `audio` and `musicPath` are omitted from `VideoCheckResult`, and unloaded `audioFile` beats never emit false `MISSING_BEAT_DURATION`.

### `checkVideo` & `renderVideo`

- **`checkVideo(docOrCompiled, storyboard, options?)`:**
  - Runs FFmpeg-free, network-free spatial, beat-WAV/music readability, and CFR timeline audits; accepts `DocumentInput | CompiledDocument` (reusing caller-owned `CompiledDocument` without disposing; rejects `fonts`/`images` options with it).
  - Returns `hasErrors`, `spatialSummary`, `spatialDiagnostics`, `videoReport` (`formatVideoAuditText()`, labeling audio beats as `audio` and timed beats as `duration`), and optional `captionCues` (omitted when spatial, static, or timing errors block timeline resolution), `audio` (`clips`, `beatDurations`, `stats`), and `musicPath`.
- **`renderVideo(documentInput, storyboard, options)`:**
  - Requires raw `DocumentSpec` or `BuiltDocument` (rejects `CompiledDocument` with `INVALID_VALUE`), rejects colliding or directory `outputPath`/`srtPath`/`vttPath`, and throws `VideoError("VIDEO_RENDER_BLOCKED")` on preflight failures (before external audio I/O on spatial/static errors and before FFmpeg on timing errors).
  - Rasterizes across worker threads (`workers: 4`, `maxInFlight: 8`) and emits BT.709 H.264/AAC CFR `.mp4` (`+faststart`; `quality: "draft"` uses ultrafast CRF 23).

### `f10 video check` & `f10 video render` CLI

- Shares input resolution (`-` on at most one input) and repeatable `--font <path>` composition with `f10 check`/`render` (`references/diagnostics-and-cli.md` Section 4).
- `render` rejects `-` on `-o`/`--srt`/`--vtt` and colliding output paths, resolves `F10_FFMPEG_PATH` from `cwd` when containing `/` or `\` (else `PATH`), and writes status to `stdout` with throttled progress (`200ms` TTY / `2000ms` non-TTY) to `stderr`.

## 4. Diagnostics & Errors

### 20 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

- **Hard errors (12, block render, CLI exit `1`):**
  - Structure & config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
  - Targets & actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
  - Timing: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`.
- **Advisory warnings (8, non-blocking, CLI exit `0`):**
  - `UNREFERENCED_TARGET` (opt-in via `thresholds: { warnUnreferencedTargets: true }`; `report.unreferencedTargets` is always populated).
  - `HIGH_SPEECH_PACE` (measures `captionText` against `activeDurationSec`; default `> 190` WPM / `> 320` CJK CPM), `LONG_STATIC_HOLD` (default `> 8.0s`), `DURATION_BUDGET_EXCEEDED`, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`.
  - `MORPH_NO_MATCHED_TARGETS` (non-final `morph` has zero effective matched targets after `pairs`/`exclude` and falls back to `fade`; suppressed when `pairs` already failed `UNKNOWN_TARGET`).
  - `MORPH_TARGET_HIDDEN_ON_ENTRY` (destination slide owns an entrance on a morph-matched node, ancestor/subtree, or composite sub-targets; skipped for excluded/preempted nodes).

### 7 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional context (`beatKey`, `exitCode`, `workerId`, `checkResult`), separate from core `ERROR_CODES` (`47`, `references/diagnostics-and-cli.md` Section 3):

- Audio files & WAV (exit `2`): `INVALID_WAV`, `AUDIO_FILE_NOT_FOUND`.
- FFmpeg, worker pool & cancellation (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`, `VIDEO_ABORTED` (unified across all caller `AbortSignal` cancellations; `renderVideo()` preserves `caller VIDEO_ABORTED > FFMPEG_FAILED > WORKER_FAILED` precedence).
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED` (attaches `checkResult`).
