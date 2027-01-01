# Video Audio, Captions, and CLI Reference

Inspect full Node video types in `node_modules/f10-engine/dist/node/video/*.d.ts`. For storyboard DSL, canvas presets, and `target.*` selectors, see `references/video-storyboards.md`; for motion actions, camera `zoom`, and `morph`, see `references/video-motion.md`.

## 1. Beat Audio, External WAV Prep & Background Music

`"f10-engine/video"` performs zero network I/O, TTS synthesis, or disk caching. Acquire or synthesize per-beat `.wav` narration clips outside `f10` (matching the explicit asset boundary of `assetFile` and `storyboard.music`) and reference them via `beat.audioFile`, or author silent or music-backed beats with `beat.durationSec`.

### Per-Beat `.wav` Loading, Prep & Mastering

- Path resolution: `beat.audioFile` resolves relative to `baseDir` (`dirname(storyboard)` in CLI, `process.cwd()` for stdin or default); missing paths, directories, and non-regular files throw `VideoError("AUDIO_FILE_NOT_FOUND")` with `beatKey`.
- WAV format bounds: Pure-TS RIFF/WAVE parsing accepts PCM 16-, 24-, or 32-bit or IEEE float32, 1 or 2 channels, at `8_000..=192_000 Hz`.
- WAV errors and deduplication: Corrupt headers, streaming sentinels, and non-finite float32 samples throw `VideoError("INVALID_WAV")` with `beatKey`; repeated `audioFile` paths within one storyboard deduplicate disk reads and parses deterministically.
- WYSIWYG passthrough: Beat WAV bytes pass through without silence trimming, per-clip RMS leveling, or intermediate PCM16 re-encoding.
- Preparing external clips: Convert `.mp3` or `.m4a` or wrap raw headerless PCM into `.wav` before passing to `beat.audioFile`:

```bash
# Convert MP3/M4A to WAV
ffmpeg -y -i raw.mp3 audio/beat-01.wav
# Wrap raw signed 16-bit PCM into WAV
ffmpeg -y -f s16le -ar <rate> -ac <ch> -i raw.pcm audio/beat-01.wav
```

- Narration mastering: Assembles beat clips onto the solved CFR frame grid with `0.000 ms` drift, keeping internal voice scratch files in IEEE float32 (`pcm_f32le`).
- Loudness normalization: Runs 2-pass `-16 LUFS`, `-1.5 dBTP`, `11 LU` mastering before quantizing once to 48 kHz 16-bit stereo WAV.
- Voiceless timelines: Timelines without narration or music emit silent stereo with `normalizationType: "silent"`.

### Background Music (`StoryboardMusicSpec` & Mixing)

Configured solely in `StoryboardSpec.music` (no CLI override). `file` resolves relative to `baseDir`; `startOffsetSec` at or beyond decoded track duration throws `F10Error("INVALID_VALUE")` during `renderVideo()`.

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

- Runtime mixing: FFmpeg decodes `.wav`, `.mp3`, `.flac`, and `.m4a`, slices `startOffsetSec`, and loops with a `50ms` crossfade (`loop: false` trims).
- Bus leveling: Levels voice and music buses independently to `-16 LUFS` with a `-1.5 dBTP` cap via 4x-oversampled `alimiter`.
- Ducking: Inter-beat pauses merge via `duckHoldSec` while silent `beat.durationSec` beats stay unducked; on voiceless timelines, active music renders unducked at `~ -16 + volumeDb` LUFS (`-22 LUFS` default).

## 2. Sidecar Captions (`.srt` & `.vtt`)

- Sidecar-only cues: Captions are sidecar-only (no burned-in caption gutters); every beat with non-empty `beat.caption` emits a `CaptionCue` whose `endSec` clamps to outgoing transition start when duration stays positive, while omitting `beat.caption` emits no cue.
- Formatters: `formatSrt()` and `formatVtt()` consume `checkResult.captionCues`, reject non-arrays with `INVALID_VALUE`, and return `""` and `"WEBVTT\n"` on empty cues.
- Wrapping and escaping: Both formatters default `maxCharsPerLine` to `42` (min `10`) with Latin and CJK wrapping, monotonic ms clamping, VTT `&`, `<`, and `>` escaping, and safe `cue.id`.
- Atomic render writes: Write sidecars atomically during render via `srtPath` and `vttPath`, or CLI `--srt` and `--vtt`.

## 3. Node API & `f10 video` CLI

### Shared Preflight & `BuiltDocument` Hydration

- Hydration and conflicts: Both `checkVideo()` and `renderVideo()` apply the same `BuiltDocument` hydration relative to `baseDir ?? process.cwd()` and `options.images` or `options.fonts` conflict checks as Node `compile()` (`references/themes-assets-and-runtime.md` Section 3).
- Pre-audio-I/O order: Both run spatial and static storyboard validation (including raw duplicate `beat.id` or `beatKey` collisions and invalid draft canvas dimensions) before any `storyboard.music` or `beat.audioFile` I/O.
- Pre-audio-I/O short-circuit: When spatial or static errors exist, external audio I/O skips, `audio` and `musicPath` omit from `VideoCheckResult`, and unloaded `audioFile` beats never emit false `MISSING_BEAT_DURATION`.

### `checkVideo()`

- Execution and inputs: Runs FFmpeg-free, network-free spatial, beat-WAV, music readability, and CFR timeline audits on `DocumentInput` or `CompiledDocument`.
- Caller-owned `CompiledDocument`: Reuses `CompiledDocument` without disposing it and rejects `fonts` or `images` options alongside it.
- Return payload: Returns `hasErrors`, `spatialSummary`, `spatialDiagnostics`, `videoReport` (`formatVideoAuditText()` labels audio beats `audio` and timed beats `duration`), `audio`, `musicPath`, and optional `captionCues` when timeline resolution succeeds.

### `renderVideo()`

- Input and path guards: Requires raw `DocumentSpec` or `BuiltDocument` (rejects `CompiledDocument` with `INVALID_VALUE`) and rejects colliding or directory `outputPath`, `srtPath`, and `vttPath`.
- Preflight gate: Throws `VideoError("VIDEO_RENDER_BLOCKED")` on preflight failures, gating before external audio I/O on spatial or static errors and before FFmpeg on timing errors.
- Encoding and parallelism: Rasterizes across worker threads (`workers: 4`, `maxInFlight: 8`) and emits BT.709 H.264/AAC CFR `.mp4` with `+faststart`, using ultrafast CRF 23 under `quality: "draft"`.

### `f10 video check` & `f10 video render` CLI

- Shared flags: Shares `-` stdin resolution on at most one input and repeatable `--font <path>` composition with `f10 check` and `f10 render` (`references/diagnostics-and-cli.md` Section 4).
- Output path guards: `f10 video render` rejects `-` on `-o`, `--srt`, and `--vtt`, and rejects colliding output paths.
- FFmpeg path and progress: Resolves `F10_FFMPEG_PATH` from `cwd` when containing `/` or `\` and otherwise from `PATH`, writing status to `stdout` and throttled progress (`200ms` TTY, `2000ms` non-TTY) to `stderr`.

## 4. Diagnostics & Errors

### 20 `VIDEO_AUDIT_DIAGNOSTIC_CODES` (`isVideoAuditDiagnosticCode`)

#### Hard Errors (12, block render, CLI exit `1`)

- Structure and config: `EMPTY_STORYBOARD`, `EMPTY_SCENE`, `INVALID_VIDEO_CONFIG`, `UNKNOWN_PAGE_ID`.
- Targets and actions: `UNKNOWN_TARGET`, `AMBIGUOUS_TARGET`, `INCOMPATIBLE_ACTION_TARGET`, `DUPLICATE_ENTRANCE`, `CONFLICTING_ACTION`.
- Timing: `INVALID_TRANSITION_DURATION`, `INVALID_BEAT_TIMING`, `MISSING_BEAT_DURATION`.

#### Advisory Warnings (8, non-blocking, CLI exit `0`)

- `UNREFERENCED_TARGET`: Opt-in via `thresholds: { warnUnreferencedTargets: true }` (`report.unreferencedTargets` is always populated).
- `HIGH_SPEECH_PACE`: Measures `captionText` against `activeDurationSec` (default `> 190` WPM or `> 320` CJK CPM).
- `LONG_STATIC_HOLD`: Fires when a visual hold exceeds the threshold (default `> 8.0s`).
- `DURATION_BUDGET_EXCEEDED`: Total solved duration exceeds `targetDurationSec`.
- `ACTION_EXCEEDS_BEAT` and `ATTENTION_BEFORE_ENTRANCE`: Action runs past beat end or transition start, or attention begins before its target's entrance.
- `MORPH_NO_MATCHED_TARGETS`: Non-final `morph` has zero effective matched targets after `pairs` and `exclude` and falls back to `fade` (suppressed when `pairs` already failed `UNKNOWN_TARGET`).
- `MORPH_TARGET_HIDDEN_ON_ENTRY`: Destination slide owns an entrance on a morph-matched node, ancestor or subtree, or composite sub-targets (skipped for excluded or preempted nodes).

### 7 `VIDEO_ERROR_CODES` (`VideoError`, `isVideoError`, `isVideoErrorCode`)

Node video operational failures throw `VideoError` with optional context (`beatKey`, `exitCode`, `workerId`, `checkResult`), separate from core `ERROR_CODES` (47; `references/diagnostics-and-cli.md` Section 3):

- Audio files and WAV (exit `2`): `INVALID_WAV`, `AUDIO_FILE_NOT_FOUND`.
- FFmpeg and worker pool (exit `2`): `FFMPEG_NOT_FOUND`, `FFMPEG_FAILED`, `WORKER_FAILED`.
- Cancellation (exit `2`): `VIDEO_ABORTED` unifies all caller `AbortSignal` cancellations; `renderVideo()` preserves `caller VIDEO_ABORTED > FFMPEG_FAILED > WORKER_FAILED` precedence.
- Blocked render (exit `1`): `VIDEO_RENDER_BLOCKED`, attaching `checkResult`.
