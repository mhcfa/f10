# Helios Cloud Systems — 4-Scene Narrated Operating Briefing

End-to-end 4-scene `16:9` (`960x540pt`) narrated briefing showing how a single `f10` slide deck (`slides.ts`) compiles into print-grade PDF, editable PPTX, and an audio-driven MP4 with author-owned `slot` captions (`caption-slot`) and `.srt`/`.vtt` sidecars via a declarative storyboard (`storyboard.ts`, zero hardcoded timestamps).

Uses strictly bundled Latin variable fonts (`Instrument Sans`, `Newsreader`, `JetBrains Mono`) and zero external image or audio fixtures, so layout checks, temporal checks, and draft MP4 renders run completely offline.

## Scenes

1. **Executive Overview (`hero-overview`, `fade`)**: Accent rule `drawLine`, word-by-word `typewriter` takeaway auto-synced to beat speech, staggered KPI `popIn`, and `pulse` on operating margin.
2. **Revenue Trajectory (`revenue-trajectory`, `slide` `left`)**: `timelineBars` (`FY22`–`FY26E`) with `growBars`, `growthArrow` `drawLine`, `FY26E` bar `highlight`, and side callout `reveal`.
3. **Segment Unit Economics (`unit-economics`, `fade`)**: Segment `table` with `revealRows`, named `focusRow` on `AI Data Plane`, seamless zero-flash `focusRow` cross-fade to `Total Platform`, and takeaway `reveal`.
4. **Platform Architecture (`platform-flow`, `cut`)**: Native 4-stage `diagram` with staggered stage `popIn`, `drawConnector` (auto-fading connector labels), and pulsing `emphasisBox` on the Policy Compiler stage.

## Commands

Build `f10` once (`pnpm build`), then run commands from the repository root (outputs under `out/` and `.f10-cache/` are gitignored). PDF, PPTX, and `f10 video check` require zero external binaries; `f10 video render` requires `ffmpeg` on `PATH` (or `--ffmpeg <path>`).

### Offline verification & draft MP4 render (no API key required)

```bash
# 1. Audit slides spatial geometry (0 errors, 0 warnings)
./dist/node/bin.js check examples/narrated-briefing/slides.ts -f summary

# 2. Reuse the exact same slides for PDF and editable PPTX
./dist/node/bin.js render examples/narrated-briefing/slides.ts -o examples/narrated-briefing/out/briefing.pdf
./dist/node/bin.js render examples/narrated-briefing/slides.ts -o examples/narrated-briefing/out/briefing.pptx

# 3. Audit captions, speech expansion, targets, and CFR timeline offline (FFmpeg-free)
./dist/node/bin.js video check examples/narrated-briefing/slides.ts examples/narrated-briefing/storyboard.ts --estimate

# 4. Render a fast 720p @ 15fps draft MP4 + .srt/.vtt sidecars with silent audio track
./dist/node/bin.js video render \
  examples/narrated-briefing/slides.ts \
  examples/narrated-briefing/storyboard.ts \
  --estimate --draft \
  -o examples/narrated-briefing/out/briefing-draft.mp4 \
  --srt examples/narrated-briefing/out/briefing.srt \
  --vtt examples/narrated-briefing/out/briefing.vtt
```

### Live Gemini 3.8 TTS narration & 1080p production render

`storyboard.ts` is preconfigured for Gemini 3.8 TTS (`gemini-3.8-flash-tts`, voice `Kore`) with a domain `pronunciations` dictionary (`ARR`, `YoY`, `CAGR`, `bps`, `FY26E`, `NRR`) and an explicit spoken `say` override. Synthesized clips cache deterministically under `.f10-cache/tts/` so re-renders reuse warm audio:

```bash
export GEMINI_API_KEY="your-api-key"

# Synthesize/cache audio and verify real speech timing + caption fit
./dist/node/bin.js video check examples/narrated-briefing/slides.ts examples/narrated-briefing/storyboard.ts

# Render 1080p @ 30fps BT.709 H.264/AAC MP4 mastered to -16 LUFS stereo
./dist/node/bin.js video render \
  examples/narrated-briefing/slides.ts \
  examples/narrated-briefing/storyboard.ts \
  -o examples/narrated-briefing/out/briefing-1080p.mp4 \
  --srt examples/narrated-briefing/out/briefing.srt \
  --vtt examples/narrated-briefing/out/briefing.vtt
```
