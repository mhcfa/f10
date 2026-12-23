import { spawnSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it } from "vitest";

import { F10Error } from "../../src/errors.js";
import { assembleTimelineWav, masterNarrationAudio } from "../../src/node/video/audio.js";
import type { LoadedBeatAudio } from "../../src/node/video/beat-audio.js";
import type { ResolvedMusicBedConfig } from "../../src/node/video/config.js";
import { isVideoError } from "../../src/node/video/errors.js";
import {
  createSilenceWavPcm16,
  encodeWavFloat32,
  parseWav,
  parseWavHeader,
} from "../../src/node/video/wav.js";
import { encodeWavPcm16 } from "./wav-helpers.js";
import { beat, scene, storyboard } from "../../src/video/builders.js";
import type { DocumentTargets } from "../../src/audit.js";
import {
  DEFAULT_MUSIC_DUCK_ATTACK_SEC,
  DEFAULT_MUSIC_DUCK_DB,
  DEFAULT_MUSIC_DUCK_HOLD_SEC,
  DEFAULT_MUSIC_DUCK_RELEASE_SEC,
  DEFAULT_MUSIC_FADE_IN_SEC,
  DEFAULT_MUSIC_FADE_OUT_SEC,
  DEFAULT_MUSIC_LOOP,
  DEFAULT_MUSIC_START_OFFSET_SEC,
  DEFAULT_MUSIC_VOLUME_DB,
  VIDEO_PRESETS,
} from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

async function withIsolatedTmpDir<T>(fn: (isolatedTmp: string) => Promise<T>): Promise<T> {
  const isolatedTmp = makeTempDir("f10-isolated-tmp-");
  const prevTmpDir = process.env.TMPDIR;
  process.env.TMPDIR = isolatedTmp;
  try {
    return await fn(isolatedTmp);
  } finally {
    if (prevTmpDir === undefined) {
      delete process.env.TMPDIR;
    } else {
      process.env.TMPDIR = prevTmpDir;
    }
  }
}

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

const MINIMAL_TARGETS: DocumentTargets = {
  pages: [
    {
      page: 1,
      pageId: "p1",
      size: { width: 960, height: 540 },
      nodes: [],
      spans: [],
    },
  ],
};

function makeSineWav(
  sampleRate: number,
  durationSec: number,
  amp: number,
  channels: 1 | 2 = 1,
  freqHz = 440,
): Uint8Array {
  const frames = Math.round(sampleRate * durationSec);
  const samples = new Float32Array(frames * channels);
  for (let f = 0; f < frames; f += 1) {
    const v = Math.sin((2 * Math.PI * freqHz * f) / sampleRate) * amp;
    for (let c = 0; c < channels; c += 1) {
      samples[f * channels + c] = v;
    }
  }
  return encodeWavPcm16(samples, sampleRate, channels);
}

function rmsWindowDb(samples: Float32Array, aSec: number, bSec: number): number {
  const a = Math.round(aSec * 48_000) * 2;
  const b = Math.round(bSec * 48_000) * 2;
  let sum = 0;
  for (let i = a; i < b; i += 1) {
    const s = samples[i] ?? 0;
    sum += s * s;
  }
  const rms = Math.sqrt(sum / Math.max(1, b - a));
  return rms > 0 ? 20 * Math.log10(rms) : -120;
}

function makeDefaultMusic(
  filePath: string,
  overrides?: Partial<ResolvedMusicBedConfig>,
): ResolvedMusicBedConfig {
  return {
    filePath,
    volumeDb: DEFAULT_MUSIC_VOLUME_DB,
    duckDb: DEFAULT_MUSIC_DUCK_DB,
    fadeInSec: DEFAULT_MUSIC_FADE_IN_SEC,
    fadeOutSec: DEFAULT_MUSIC_FADE_OUT_SEC,
    loop: DEFAULT_MUSIC_LOOP,
    startOffsetSec: DEFAULT_MUSIC_START_OFFSET_SEC,
    duckAttackSec: DEFAULT_MUSIC_DUCK_ATTACK_SEC,
    duckReleaseSec: DEFAULT_MUSIC_DUCK_RELEASE_SEC,
    duckHoldSec: DEFAULT_MUSIC_DUCK_HOLD_SEC,
    ...overrides,
  };
}

describe("Scenario 6: Pure-TS timeline assembly and FFmpeg -16 LUFS 2-pass stereo mastering", () => {
  it("assembles mono, stereo, mixed mono+stereo on exact CFR grid, clamps <=10ms slack, and rejects heterogeneous rates or >10ms overruns", () => {
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b0", caption: "First", pauseAfter: 0.2 }),
            beat({ id: "b1", caption: "Second", pauseAfter: 0.2 }),
            beat({ id: "b2", caption: "Silent", durationSec: 0.5, pauseAfter: 0 }),
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([
        ["b0", 1.0],
        ["b1", 0.8],
      ]),
    });

    const monoClip = makeSineWav(24_000, 1.0, 0.2, 1, 440);
    const stereoClip = makeSineWav(24_000, 0.8, 0.3, 2, 660);

    const assembled = assembleTimelineWav(
      timeline,
      new Map([
        ["b0", monoClip],
        ["b1", stereoClip],
      ]),
    );
    expect(assembled.sampleRate).toBe(24_000);
    expect(assembled.channels).toBe(2);
    expect(assembled.frameCount).toBe(Math.round((timeline.totalFrames / 30) * 24_000));

    // Check mono beat b0 was losslessly duplicated to L and R channels at start
    const b0Start = Math.round(((timeline.scenes[0]?.beats[0]?.startFrame ?? 0) / 30) * 24_000);
    expect(assembled.samples[(b0Start + 10) * 2]).toBe(assembled.samples[(b0Start + 10) * 2 + 1]);
    expect(Math.abs(assembled.samples[(b0Start + 10) * 2] ?? 0)).toBeGreaterThan(0.01);

    // Check silent beat b2 region is zero-filled
    const b2Start = Math.round(((timeline.scenes[0]?.beats[2]?.startFrame ?? 0) / 30) * 24_000);
    expect(assembled.samples[(b2Start + 100) * 2]).toBe(0);
    expect(assembled.samples[(b2Start + 100) * 2 + 1]).toBe(0);

    // Heterogeneous sample rates -> F10Error("INVALID_VALUE")
    const clip44k = makeSineWav(44_100, 0.8, 0.2, 2);
    expect(() =>
      assembleTimelineWav(
        timeline,
        new Map([
          ["b0", monoClip],
          ["b1", clip44k],
        ]),
      ),
    ).toThrowError(F10Error);

    // Clip overrunning beat slot by > 10 ms -> F10Error("INVALID_VALUE")
    const overrunClip = makeSineWav(24_000, 1.3, 0.2, 1); // b0 slot is ~1.2s (1.0 + 0.2 pause)
    expect(() =>
      assembleTimelineWav(
        timeline,
        new Map([
          ["b0", overrunClip],
          ["b1", stereoClip],
        ]),
      ),
    ).toThrowError(F10Error);

    // Clip overrunning beat slot by 5 ms (<= 10 ms slack) -> clamped safely without error
    const b0SlotSec =
      ((timeline.scenes[0]?.beats[0]?.endFrame ?? 0) -
        (timeline.scenes[0]?.beats[0]?.startFrame ?? 0)) /
      30;
    const slackClip = makeSineWav(24_000, b0SlotSec + 0.005, 0.2, 1);
    const clamped = assembleTimelineWav(
      timeline,
      new Map([
        ["b0", slackClip],
        ["b1", stereoClip],
      ]),
    );
    expect(clamped.frameCount).toBe(assembled.frameCount);
  });

  it("masters mono 24 kHz narration to canonical bitexact 48 kHz stereo at -16.0 ± 0.5 LUFS with 0 sample drift", async () => {
    const outDir = makeTempDir("f10-master-out-");
    const outPath = join(outDir, "nested", "narration.wav");

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b0", caption: "First beat.", pauseAfter: 0.35 }),
            beat({ id: "b1", caption: "Second beat.", pauseAfter: 0.6 }),
          ],
        }),
      ],
    });

    const clip0 = makeSineWav(24_000, 1.5, 10 ** (-22 / 20) * Math.SQRT2, 1, 320);
    const clip1 = makeSineWav(24_000, 1.25, 10 ** (-22 / 20) * Math.SQRT2, 1, 440);

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([
        ["b0", 1.5],
        ["b1", 1.25],
      ]),
    });

    const clips = new Map([
      ["b0", clip0],
      ["b1", clip1],
    ]);

    const [res1, res2] = await withIsolatedTmpDir(async (isolatedTmp) => {
      const r1 = await masterNarrationAudio(timeline, clips, { outputPath: outPath });
      const r2 = await masterNarrationAudio(timeline, clips);
      expect(readdirSync(isolatedTmp)).toEqual([]);
      return [r1, r2] as const;
    });

    // Canonical 44-byte 48 kHz 16-bit stereo WAV
    expect(res1.sampleRate).toBe(48_000);
    expect(res1.channels).toBe(2);
    expect(res1.frameCount).toBe(Math.round((timeline.totalFrames / 30) * 48_000));
    expect(res1.durationDriftMs).toBe(0);
    expect(res1.wavBytes.byteLength).toBe(44 + res1.frameCount * 4);
    const header = parseWavHeader(res1.wavBytes);
    expect(header.frameCount).toBe(res1.frameCount);

    // Bit-for-bit determinism (-map_metadata -1 -fflags +bitexact)
    expect(Buffer.compare(res1.wavBytes, res2.wavBytes)).toBe(0);

    // Output file committed atomically matching wavBytes
    expect(res1.outputPath).toBe(outPath);
    expect(existsSync(outPath)).toBe(true);
    expect(Buffer.compare(readFileSync(outPath), res1.wavBytes)).toBe(0);

    // Loudness accuracy: -16.0 ± 0.5 LUFS (no -3 dB pan-law drop!) & <= -1.4 dBTP
    expect(res1.loudness.normalizationType).toBe("linear");
    expect(res1.loudness.outputLufs).not.toBeNull();
    expect(res1.loudness.outputLufs ?? 0).toBeGreaterThanOrEqual(-16.5);
    expect(res1.loudness.outputLufs ?? 0).toBeLessThanOrEqual(-15.5);
    expect(res1.loudness.outputTruePeakDbtp ?? 0).toBeLessThanOrEqual(-1.4);
  }, 20_000);

  it("handles mixed sample rates (24 kHz mono + 44.1 kHz stereo), high-crest dynamic fallback, short <400ms bypass, and all-silent fast path", async () => {
    // 1. Mixed sample rates (24 kHz mono + 44.1 kHz stereo)
    const mixedSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "m0", caption: "24k mono", pauseAfter: 0.2 }),
            beat({ id: "m1", caption: "44.1k stereo", pauseAfter: 0.3 }),
          ],
        }),
      ],
    });
    const mixedTl = solveVideoTimeline({
      storyboard: mixedSb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([
        ["m0", 1.0],
        ["m1", 1.0],
      ]),
    });
    const mixedRes = await masterNarrationAudio(
      mixedTl,
      new Map([
        ["m0", makeSineWav(24_000, 1.0, 0.12, 1, 350)],
        ["m1", makeSineWav(44_100, 1.0, 0.12, 2, 500)],
      ]),
    );
    expect(mixedRes.sampleRate).toBe(48_000);
    expect(mixedRes.channels).toBe(2);
    expect(mixedRes.durationDriftMs).toBe(0);
    expect(mixedRes.loudness.outputLufs ?? 0).toBeGreaterThanOrEqual(-16.6);
    expect(mixedRes.loudness.outputLufs ?? 0).toBeLessThanOrEqual(-15.4);

    // 2. High-crest spike clip -> automatic dynamic fallback without clipping > -1.4 dBTP
    const spikeSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "sp", caption: "Spiky clip", pauseAfter: 0.2 })],
        }),
      ],
    });
    const spikeTl = solveVideoTimeline({
      storyboard: spikeSb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([["sp", 4.0]]),
    });
    const spikeSamples = new Float32Array(24_000 * 4);
    // Low body (-30 dBFS) + realistic 5ms high-crest bursts (~-0.44 dBTP) over 4s (>3s EBU R128 window)
    const lowBody = 10 ** (-30 / 20) * Math.SQRT2;
    for (let i = 0; i < spikeSamples.length; i += 1) {
      spikeSamples[i] = Math.sin((2 * Math.PI * 300 * i) / 24_000) * lowBody;
    }
    for (const startIdx of [8_000, 32_000, 64_000, 80_000]) {
      for (let j = 0; j < 120; j += 1) {
        spikeSamples[startIdx + j] = Math.sin((2 * Math.PI * 1000 * j) / 24_000) * 0.95;
      }
    }
    const spikeRes = await masterNarrationAudio(
      spikeTl,
      new Map([["sp", encodeWavPcm16(spikeSamples, 24_000, 1)]]),
    );
    expect(spikeRes.loudness.normalizationType).toBe("dynamic");
    expect(spikeRes.loudness.outputTruePeakDbtp ?? 0).toBeLessThanOrEqual(-1.4);
    expect(spikeRes.durationDriftMs).toBe(0);

    // 3. Very short < 400 ms clip -> non-finite Pass 1 -> clean 1-pass bypass
    const shortSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "sh", caption: "Tiny", pauseAfter: 0 })],
        }),
      ],
    });
    const shortTl = solveVideoTimeline({
      storyboard: shortSb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([["sh", 0.2]]),
    });
    const shortRes = await masterNarrationAudio(
      shortTl,
      new Map([["sh", makeSineWav(24_000, 0.2, 0.15, 1, 440)]]),
    );
    expect(shortRes.loudness.normalizationType).toBe("bypass");
    expect(shortRes.sampleRate).toBe(48_000);
    expect(shortRes.channels).toBe(2);
    expect(shortRes.durationDriftMs).toBe(0);

    // 3b. Near-silent below-gate clip (-80 dBFS over 2s -> Pass 1 input_i = -inf -> bypass)
    const nearSilentTl = solveVideoTimeline({
      storyboard: shortSb,
      targets: MINIMAL_TARGETS,
      video: { widthPx: 1920, heightPx: 1080, fps: 24 },
      beatDurations: new Map([["sh", 73 / 24]]),
    });
    const nearSilentRes = await masterNarrationAudio(
      nearSilentTl,
      new Map([["sh", makeSineWav(24_000, 73 / 24, 10 ** (-80 / 20) * Math.SQRT2, 1, 440)]]),
    );
    expect(nearSilentRes.loudness.normalizationType).toBe("bypass");
    expect(nearSilentRes.frameCount).toBe(Math.round((nearSilentTl.totalFrames / 24) * 48_000));
    expect(nearSilentRes.durationDriftMs).toBe(0);

    // 4. All-silent timeline (zero clips AND zero-amplitude clip) -> no ffmpeg invocation
    const silentSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "si", caption: "Quiet", durationSec: 1.0, pauseAfter: 0 })],
        }),
      ],
    });
    const silentTl = solveVideoTimeline({
      storyboard: silentSb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
    });
    const silentRes = await masterNarrationAudio(silentTl, new Map(), {
      ffmpegPath: "/nonexistent/ffmpeg-never-invoked",
    });
    expect(silentRes.loudness.normalizationType).toBe("silent");
    expect(silentRes.frameCount).toBe(48_000);
    expect(silentRes.durationDriftMs).toBe(0);

    const zeroClipRes = await masterNarrationAudio(
      silentTl,
      new Map([["si", createSilenceWavPcm16(24_000, 24_000, 1)]]),
      { ffmpegPath: "/nonexistent/ffmpeg-never-invoked" },
    );
    expect(zeroClipRes.loudness.normalizationType).toBe("silent");
    expect(zeroClipRes.frameCount).toBe(48_000);
  }, 20_000);

  it("eliminates 1-sample drift on non-divisible uniform sample rates (44.1 kHz @ 24 fps, 22.05 kHz @ 24 fps, 16 kHz @ 60 fps)", async () => {
    const cases: readonly {
      readonly label: string;
      readonly sampleRate: number;
      readonly fps: number;
      readonly totalFrames: number;
      readonly expectedSamples: number;
    }[] = [
      {
        label: "44.1 kHz @ 24 fps (73 frames)",
        sampleRate: 44_100,
        fps: 24,
        totalFrames: 73,
        expectedSamples: 146_000,
      },
      {
        label: "22.05 kHz @ 24 fps (73 frames)",
        sampleRate: 22_050,
        fps: 24,
        totalFrames: 73,
        expectedSamples: 146_000,
      },
      {
        label: "16 kHz @ 60 fps (121 frames)",
        sampleRate: 16_000,
        fps: 60,
        totalFrames: 121,
        expectedSamples: 96_800,
      },
    ];

    for (const c of cases) {
      const sb = storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [beat({ id: "u0", caption: c.label, pauseAfter: 0 })],
          }),
        ],
      });
      const durSec = c.totalFrames / c.fps;
      const tl = solveVideoTimeline({
        storyboard: sb,
        targets: MINIMAL_TARGETS,
        video: { widthPx: 1920, heightPx: 1080, fps: c.fps },
        beatDurations: new Map([["u0", durSec]]),
      });
      expect(tl.totalFrames, c.label).toBe(c.totalFrames);

      const res = await masterNarrationAudio(
        tl,
        new Map([["u0", makeSineWav(c.sampleRate, durSec, 0.2, 1, 440)]]),
      );
      expect(res.sampleRate, c.label).toBe(48_000);
      expect(res.channels, c.label).toBe(2);
      expect(res.frameCount, c.label).toBe(c.expectedSamples);
      expect(res.durationDriftMs, c.label).toBe(0);
    }
  }, 20_000);

  it("throws FFMPEG_NOT_FOUND for missing executable, FFMPEG_FAILED with exitCode, cleans f10-audio-* temp dirs, and treats empty loudnorm fields as non-finite", async () => {
    const sb = storyboard({
      scenes: [
        scene({ pageId: "p1", beats: [beat({ id: "e0", caption: "Err", pauseAfter: 0.2 })] }),
      ],
    });
    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([["e0", 1.0]]),
    });
    const clips = new Map([["e0", makeSineWav(24_000, 1.0, 0.2, 1)]]);

    await withIsolatedTmpDir(async (isolatedTmp) => {
      await expect(
        masterNarrationAudio(tl, clips, { ffmpegPath: "/definitely/does/not/exist/ffmpeg" }),
      ).rejects.toMatchObject({ name: "VideoError", code: "FFMPEG_NOT_FOUND" });
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });

    // Create a fake ffmpeg script that exits with code 42
    const dir = makeTempDir("f10-fake-ffmpeg-");
    const fakeBin = join(dir, "fake-ffmpeg.sh");
    writeFileSync(fakeBin, "#!/bin/sh\necho 'simulated failure' >&2\nexit 42\n", { mode: 0o755 });

    await withIsolatedTmpDir(async (isolatedTmp) => {
      let caught: unknown;
      try {
        await masterNarrationAudio(tl, clips, { ffmpegPath: fakeBin });
      } catch (err: unknown) {
        caught = err;
      }
      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("FFMPEG_FAILED");
        expect(caught.exitCode).toBe(42);
        expect(caught.message).toContain("simulated failure");
      }
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });

    // Fake ffmpeg returning empty-string loudnorm field ("input_i": "") must fall back to bypass (NaN, not 0)
    const expectedFrames = Math.round((tl.totalFrames / 30) * 48_000);
    const cannedWav = join(dir, "canned.wav");
    writeFileSync(cannedWav, createSilenceWavPcm16(expectedFrames, 48_000, 2));
    const emptyFieldBin = join(dir, "empty-loudnorm.sh");
    writeFileSync(
      emptyFieldBin,
      [
        "#!/bin/sh",
        'case "$*" in',
        '  *"-f null"*)',
        '    echo \'{"input_i":"","input_lra":"1.0","input_tp":"-2.0","input_thresh":"-26.0","target_offset":"0.0"}\' >&2',
        "    exit 0",
        "    ;;",
        "  *)",
        "    for last; do :; done",
        `    cp ${JSON.stringify(cannedWav)} "$last"`,
        "    exit 0",
        "    ;;",
        "esac",
        "",
      ].join("\n"),
      { mode: 0o755 },
    );
    const emptyFieldRes = await masterNarrationAudio(tl, clips, { ffmpegPath: emptyFieldBin });
    expect(emptyFieldRes.loudness.normalizationType).toBe("bypass");
    expect(emptyFieldRes.loudness.inputLufs).toBeNull();
  }, 20_000);

  it("round-trips unclipped float32 WAV via encodeWavFloat32 and rejects non-finite samples", () => {
    const raw = new Float32Array([-2.25, 0, -0, 1.75, 0.5, -0.5]);
    const encoded = encodeWavFloat32(raw, 48_000, 2);
    const header = parseWavHeader(encoded);
    expect(header.audioFormat).toBe("float");
    expect(header.bitsPerSample).toBe(32);
    expect(header.channels).toBe(2);
    expect(header.sampleRate).toBe(48_000);
    expect(header.frameCount).toBe(3);

    const decoded = parseWav(encoded);
    expect(decoded.samples[0]).toBeCloseTo(-2.25, 6);
    expect(Object.is(decoded.samples[2], 0)).toBe(true);
    expect(decoded.samples[3]).toBeCloseTo(1.75, 6);

    expect(() => encodeWavFloat32(new Float32Array([Number.NaN, 0]), 48_000, 2)).toThrowError(
      F10Error,
    );
  });

  it("decodes MP3 with embedded cover art, loops clicklessly, trims non-looping tracks, and enforces music errors (Scenario 3)", async () => {
    const dir = makeTempDir("f10-music-s3-");
    const srcWavPath = join(dir, "src.wav");
    const coverPngPath = join(dir, "cover.png");
    const mp3ArtPath = join(dir, "bed-with-art.mp3");

    // 1.5s stereo WAV -> encode to MP3 with attached PNG album art
    writeFileSync(srcWavPath, makeSineWav(48_000, 1.5, 0.25, 2, 220));
    const pngRes = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-hide_banner",
        "-f",
        "lavfi",
        "-i",
        "color=c=red:s=16x16:d=0.1",
        "-frames:v",
        "1",
        coverPngPath,
      ],
      { encoding: "utf8" },
    );
    expect(pngRes.status, pngRes.stderr).toBe(0);

    const mp3Res = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-hide_banner",
        "-i",
        srcWavPath,
        "-i",
        coverPngPath,
        "-map",
        "0:a:0",
        "-map",
        "1:v:0",
        "-c:a",
        "libmp3lame",
        "-b:a",
        "128k",
        "-c:v",
        "png",
        "-disposition:v:0",
        "attached_pic",
        mp3ArtPath,
      ],
      { encoding: "utf8" },
    );
    expect(mp3Res.status, mp3Res.stderr).toBe(0);

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "s0", durationSec: 4.0, pauseAfter: 0 })],
        }),
      ],
    });
    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
    });
    const expectedFrames = Math.round((tl.totalFrames / 30) * 48_000);

    const makeMusicOpt = (overrides: Partial<ResolvedMusicBedConfig>): ResolvedMusicBedConfig =>
      makeDefaultMusic(mp3ArtPath, { fadeInSec: 0.2, fadeOutSec: 0.3, ...overrides });

    // 1. Loop MP3 with embedded cover art to exact 4.0s expectedFrames (0.000 ms drift) & determinism
    const loopA = await masterNarrationAudio(tl, new Map(), { music: makeMusicOpt({}) });
    const loopB = await masterNarrationAudio(tl, new Map(), { music: makeMusicOpt({}) });
    expect(loopA.sampleRate).toBe(48_000);
    expect(loopA.channels).toBe(2);
    expect(loopA.frameCount).toBe(expectedFrames);
    expect(loopA.durationDriftMs).toBe(0);
    expect(Buffer.compare(loopA.wavBytes, loopB.wavBytes)).toBe(0);
    expect(["linear", "dynamic"]).toContain(loopA.loudness.normalizationType);
    // Looped music stays audible past the 1.5s track length (at 2.5s..3.2s)
    const loopDecoded = parseWav(loopA.wavBytes);
    expect(rmsWindowDb(loopDecoded.samples, 2.5, 3.2)).toBeGreaterThan(-40);
    // Fade-in starts at 0 and fade-out ends at 0
    expect(Math.abs(loopDecoded.samples[0] ?? 0)).toBeLessThan(0.002);
    expect(Math.abs(loopDecoded.samples[(expectedFrames - 1) * 2] ?? 0)).toBeLessThan(0.002);

    // 2. Non-looping track shorter than timeline fades out cleanly and zero-fills remainder
    const noLoopRes = await masterNarrationAudio(tl, new Map(), {
      music: makeMusicOpt({ filePath: srcWavPath, loop: false, fadeInSec: 0.1, fadeOutSec: 0.3 }),
    });
    expect(noLoopRes.frameCount).toBe(expectedFrames);
    expect(noLoopRes.durationDriftMs).toBe(0);
    const noLoopDecoded = parseWav(noLoopRes.wavBytes);
    expect(rmsWindowDb(noLoopDecoded.samples, 0.4, 1.0)).toBeGreaterThan(-40);
    // Past 1.55s track end, tail is cleanly zero-filled
    expect(rmsWindowDb(noLoopDecoded.samples, 1.7, 3.9)).toBeLessThan(-90);

    // 3. Post-offset loop works when startOffsetSec < durationSec, and rejects >= durationSec
    const offsetLoop = await masterNarrationAudio(tl, new Map(), {
      music: makeMusicOpt({ filePath: srcWavPath, startOffsetSec: 0.5, loop: true }),
    });
    expect(offsetLoop.frameCount).toBe(expectedFrames);
    expect(offsetLoop.durationDriftMs).toBe(0);

    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeMusicOpt({ filePath: srcWavPath, startOffsetSec: 1.5 }),
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeMusicOpt({ filePath: srcWavPath, startOffsetSec: 5.0 }),
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // 4. Corrupt non-audio file and 0-frame WAV throw VideoError("FFMPEG_FAILED")
    const corruptPath = join(dir, "not-audio.mp3");
    writeFileSync(corruptPath, "definitely not audio bytes", "utf8");
    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeMusicOpt({ filePath: corruptPath }),
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "FFMPEG_FAILED" });

    const zeroFramePath = join(dir, "zero-frame.wav");
    writeFileSync(zeroFramePath, createSilenceWavPcm16(0, 48_000, 2));
    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeMusicOpt({ filePath: zeroFramePath }),
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "FFMPEG_FAILED" });

    // 5. Missing file throws VideoError("AUDIO_FILE_NOT_FOUND")
    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeMusicOpt({ filePath: join(dir, "missing.mp3") }),
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "AUDIO_FILE_NOT_FOUND" });
  }, 30_000);

  it("levels loud vs quiet music independently, ducks across gap-merged voiced clips without pumping, caps true peak, and keeps silent/music-only levels accurate (Scenario 4)", async () => {
    const dir = makeTempDir("f10-music-s4-");
    const loudMusicPath = join(dir, "loud-8lufs.wav");
    const quietMusicPath = join(dir, "quiet-24lufs.wav");
    const silentMusicPath = join(dir, "silent.wav");

    writeFileSync(loudMusicPath, makeSineWav(48_000, 3.0, 10 ** (-8 / 20) * Math.SQRT2, 2, 220));
    writeFileSync(quietMusicPath, makeSineWav(48_000, 3.0, 10 ** (-24 / 20) * Math.SQRT2, 2, 220));
    writeFileSync(silentMusicPath, createSilenceWavPcm16(48_000 * 2, 48_000, 2));

    // Timeline: 2.0s silent timed intro + 1.5s voice1 + 0.35s pause + 1.5s voice2 + 0.6s pause + 2.5s silent timed outro
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "intro", durationSec: 2.0, pauseAfter: 0 }),
            beat({ id: "v1", caption: "First voiced beat.", pauseAfter: 0.35 }),
            beat({ id: "v2", caption: "Second voiced beat.", pauseAfter: 0.6 }),
            beat({ id: "outro", durationSec: 2.5, pauseAfter: 0 }),
          ],
        }),
      ],
    });
    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([
        ["v1", 1.5],
        ["v2", 1.5],
      ]),
    });

    const v1Clip = makeSineWav(24_000, 1.5, 10 ** (-22 / 20) * Math.SQRT2, 1, 330);
    const v2Clip = makeSineWav(24_000, 1.5, 10 ** (-22 / 20) * Math.SQRT2, 1, 440);
    const clips = new Map([
      ["v1", v1Clip],
      ["v2", v2Clip],
    ]);

    const loudRes = await masterNarrationAudio(tl, clips, {
      music: makeDefaultMusic(loudMusicPath),
    });
    const quietRes = await masterNarrationAudio(tl, clips, {
      music: makeDefaultMusic(quietMusicPath),
    });
    const expectedFrames = Math.round((tl.totalFrames / 30) * 48_000);

    expect(loudRes.frameCount).toBe(expectedFrames);
    expect(quietRes.frameCount).toBe(expectedFrames);
    expect(loudRes.durationDriftMs).toBe(0);
    expect(quietRes.durationDriftMs).toBe(0);
    expect(loudRes.loudness.outputTruePeakDbtp ?? 0).toBeLessThanOrEqual(-1.4);
    expect(quietRes.loudness.outputTruePeakDbtp ?? 0).toBeLessThanOrEqual(-1.4);

    const loudDecoded = parseWav(loudRes.wavBytes);
    const quietDecoded = parseWav(quietRes.wavBytes);

    // Intro (0.7..1.5s, unducked after 0.5s fade-in, before 1.75s duck attack)
    const loudIntroDb = rmsWindowDb(loudDecoded.samples, 0.7, 1.5);
    const quietIntroDb = rmsWindowDb(quietDecoded.samples, 0.7, 1.5);
    expect(Math.abs(loudIntroDb - quietIntroDb)).toBeLessThanOrEqual(1.0);

    // Inter-beat 0.35s pause (3.55..3.80s): voice is silent here, so ONLY ducked music is present!
    // Must stay ducked (~8 dB below intro) because 0.35s <= duckHoldSec (1.0s) — zero pumping.
    const loudPauseDb = rmsWindowDb(loudDecoded.samples, 3.55, 3.8);
    const quietPauseDb = rmsWindowDb(quietDecoded.samples, 3.55, 3.8);
    expect(Math.abs(loudPauseDb - quietPauseDb)).toBeLessThanOrEqual(1.0);
    expect(loudIntroDb - loudPauseDb).toBeGreaterThan(6.5);
    expect(loudIntroDb - loudPauseDb).toBeLessThan(9.5);

    // Silent timed outro (6.2..6.8s, after 0.6s release from 5.35s, before 1.5s fade-out at 6.95s)
    // Must return to unducked intro level (confirming silent timed beats are NOT ducked).
    const loudOutroDb = rmsWindowDb(loudDecoded.samples, 6.2, 6.8);
    expect(Math.abs(loudOutroDb - loudIntroDb)).toBeLessThanOrEqual(1.0);

    // Hot voice + hot music (+12 dB unducked) stays <= -1.4 dBTP via 4x-oversampled alimiter
    const hotRes = await masterNarrationAudio(tl, clips, {
      music: { ...makeDefaultMusic(loudMusicPath), volumeDb: 12, duckDb: 0 },
    });
    expect(hotRes.frameCount).toBe(expectedFrames);
    expect(hotRes.durationDriftMs).toBe(0);
    expect(hotRes.loudness.outputTruePeakDbtp ?? 0).toBeLessThanOrEqual(-1.4);

    // Music-only (empty clips): stays at ~ targetLufs + volumeDb (-22 LUFS), NOT boosted to -16 LUFS
    const musicOnlyRes = await masterNarrationAudio(tl, new Map(), {
      music: makeDefaultMusic(loudMusicPath),
    });
    expect(musicOnlyRes.frameCount).toBe(expectedFrames);
    expect(musicOnlyRes.durationDriftMs).toBe(0);
    expect(["linear", "dynamic"]).toContain(musicOnlyRes.loudness.normalizationType);
    expect(musicOnlyRes.loudness.outputLufs).not.toBeNull();
    expect(musicOnlyRes.loudness.outputLufs ?? 0).toBeGreaterThan(-25);
    expect(musicOnlyRes.loudness.outputLufs ?? 0).toBeLessThan(-19);

    // Narration-only parity: music: undefined matches all-silent music file path cleanly
    const voiceOnlyA = await masterNarrationAudio(tl, clips);
    const voiceOnlySilentMusic = await masterNarrationAudio(tl, clips, {
      music: makeDefaultMusic(silentMusicPath),
    });
    expect(Buffer.compare(voiceOnlyA.wavBytes, voiceOnlySilentMusic.wavBytes)).toBe(0);
    expect(voiceOnlySilentMusic.loudness).toEqual(voiceOnlyA.loudness);

    // Silent timeline + silent music -> silent fast path
    const allSilent = await masterNarrationAudio(tl, new Map(), {
      music: makeDefaultMusic(silentMusicPath),
    });
    expect(allSilent.loudness.normalizationType).toBe("silent");
  }, 30_000);

  it("masters LoadedBeatAudio float32 clips and rejects aborted AbortSignal with VIDEO_ABORTED before assertMusicFileReadable and fast paths (Scenario 7)", async () => {
    const dir = makeTempDir("f10-audio-abort-upfront-");
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "b0", audioFile: "b0.wav", pauseAfter: 0.2 })],
        }),
      ],
    });
    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([["b0", 1.0]]),
    });

    // LoadedBeatAudio with float32 clip masters cleanly
    const f32Samples = new Float32Array(24_000);
    const amp = 10 ** (-22 / 20) * Math.SQRT2;
    for (let i = 0; i < f32Samples.length; i += 1) {
      f32Samples[i] = Math.sin((2 * Math.PI * 440 * i) / 24_000) * amp;
    }
    const f32Bytes = encodeWavFloat32(f32Samples, 24_000, 1);
    const loadedClip: LoadedBeatAudio = {
      beatKey: "b0",
      sceneIndex: 0,
      beatIndex: 0,
      wavPath: join(dir, "b0.wav"),
      wavBytes: f32Bytes,
      durationSec: 1.0,
      sampleRate: 24_000,
      channels: 1,
      frameCount: 24_000,
    };
    const f32Res = await masterNarrationAudio(tl, new Map([["b0", loadedClip]]));
    expect(f32Res.sampleRate).toBe(48_000);
    expect(f32Res.channels).toBe(2);
    expect(f32Res.durationDriftMs).toBe(0);

    // Pre-aborted signal throws VIDEO_ABORTED before assertMusicFileReadable (even with missing music file)
    const preAborted = new AbortController();
    preAborted.abort(new Error("caller cancel"));

    await expect(
      masterNarrationAudio(tl, new Map(), {
        music: makeDefaultMusic(join(dir, "definitely-missing-music.mp3")),
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "VIDEO_ABORTED" });

    // Pre-aborted signal throws VIDEO_ABORTED on silent fast path (never writes outputPath)
    const silentOutPath = join(dir, "should-not-exist-silent.wav");
    await expect(
      masterNarrationAudio(tl, new Map(), {
        outputPath: silentOutPath,
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "VIDEO_ABORTED" });
    expect(existsSync(silentOutPath)).toBe(false);

    // Pre-aborted signal throws VIDEO_ABORTED on voiced timeline before spawning ffmpeg
    await expect(
      masterNarrationAudio(tl, new Map([["b0", loadedClip]]), {
        ffmpegPath: "/nonexistent/ffmpeg",
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "VIDEO_ABORTED" });
  }, 20_000);

  it("escalates SIGTERM to SIGKILL on abort when ffmpeg ignores SIGTERM and maps caller abort to VIDEO_ABORTED", async () => {
    const dir = makeTempDir("f10-audio-sigkill-");
    const fakeFfmpeg = join(dir, "ignore-sigterm.sh");
    writeFileSync(
      fakeFfmpeg,
      `#!/bin/sh\nexec "${process.execPath}" -e "process.on('SIGTERM', () => {}); setInterval(() => {}, 1000);"\n`,
      "utf8",
    );
    chmodSync(fakeFfmpeg, 0o755);

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "b1", caption: "First." }), beat({ id: "b2", caption: "Second." })],
        }),
      ],
    });
    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: MINIMAL_TARGETS,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: new Map([
        ["b1", 1.0],
        ["b2", 1.0],
      ]),
    });
    const clipA = makeSineWav(24_000, 1.0, 0.25, 1, 440);
    const clips = new Map([
      ["b1", clipA],
      ["b2", clipA],
    ]);

    const controller = new AbortController();
    setTimeout(() => controller.abort(new Error("user cancel")), 50);

    const started = performance.now();
    await withIsolatedTmpDir(async (isolatedTmp) => {
      await expect(
        masterNarrationAudio(tl, clips, {
          ffmpegPath: fakeFfmpeg,
          signal: controller.signal,
        }),
      ).rejects.toMatchObject({
        name: "VideoError",
        code: "VIDEO_ABORTED",
      });
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });
    const elapsedMs = performance.now() - started;
    expect(elapsedMs).toBeLessThan(8_000);
  }, 12_000);
});
