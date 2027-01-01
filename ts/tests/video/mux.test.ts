import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it } from "vitest";

import { F10Error } from "../../src/errors.js";
import { isVideoError } from "../../src/node/video/errors.js";
import {
  BT709_VIDEO_FILTER,
  buildFfmpegMuxArgs,
  openFfmpegMuxSession,
} from "../../src/node/video/mux.js";
import { createSilenceWavPcm16 } from "../../src/node/video/wav.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

function makeSolidRgbaFrame(
  widthPx: number,
  heightPx: number,
  r: number,
  g: number,
  b: number,
): Uint8Array {
  const out = new Uint8Array(widthPx * heightPx * 4);
  for (let i = 0; i < out.length; i += 4) {
    out[i] = r;
    out[i + 1] = g;
    out[i + 2] = b;
    out[i + 3] = 255;
  }
  return out;
}

describe("Scenario 4: FFmpeg BT.709 H.264/AAC CFR muxing, final vs draft, and EPIPE handling", () => {
  it("builds deterministic FFmpeg args without -shortest and validates options", () => {
    const finalArgs = buildFfmpegMuxArgs({
      widthPx: 1920,
      heightPx: 1080,
      fps: 30,
      audioWavPath: "/tmp/narration.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    expect(finalArgs).toContain(BT709_VIDEO_FILTER);
    expect(finalArgs).toContain("-profile:v");
    expect(finalArgs).toContain("high");
    expect(finalArgs).toContain("-crf");
    expect(finalArgs).toContain("18");
    expect(finalArgs).toContain("-preset");
    expect(finalArgs).toContain("medium");
    expect(finalArgs).toContain("+faststart");
    expect(finalArgs).not.toContain("-shortest");

    const draftArgs = buildFfmpegMuxArgs({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
      audioWavPath: "/tmp/narration.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "draft",
      ffmpegPath: "ffmpeg",
    });
    expect(draftArgs).toContain("-preset");
    expect(draftArgs).toContain("ultrafast");
    expect(draftArgs).toContain("23");
    expect(draftArgs).not.toContain("-profile:v");
    expect(draftArgs).not.toContain("-shortest");

    for (const badVideo of [
      { widthPx: 1921, heightPx: 1080, fps: 30 },
      { widthPx: 4, heightPx: 20_000, fps: 500 },
      { widthPx: 16_384, heightPx: 16_384, fps: 30 },
      { widthPx: 1920, heightPx: 1080, fps: 121 },
    ]) {
      const badOpts = {
        ...badVideo,
        audioWavPath: "/tmp/a.wav",
        outputMp4Path: "/tmp/o.mp4",
        quality: "final" as const,
        ffmpegPath: "ffmpeg",
      };
      expect(() => buildFfmpegMuxArgs(badOpts)).toThrowError(F10Error);
      expect(() => openFfmpegMuxSession(badOpts)).toThrowError(F10Error);
    }

    // Bogus non-AbortSignal objects matching AbortSignalLike still fail fast with F10Error("INVALID_VALUE")
    expect(() =>
      openFfmpegMuxSession({
        widthPx: 64,
        heightPx: 64,
        fps: 15,
        audioWavPath: "/tmp/a.wav",
        outputMp4Path: "/tmp/o.mp4",
        quality: "draft",
        ffmpegPath: "ffmpeg",
        signal: {
          aborted: true,
          addEventListener: () => undefined,
          removeEventListener: () => undefined,
        },
      }),
    ).toThrowError(F10Error);
  });

  it("muxes BT.709 H.264/AAC CFR +faststart MP4s with static-hold repeatCount for both final and draft qualities", async () => {
    const dir = makeTempDir("f10-mux-real-");

    for (const quality of ["final", "draft"] as const) {
      const widthPx = 160;
      const heightPx = 90;
      const fps = quality === "draft" ? 15 : 30;
      const totalFrames = fps; // 1.0s exact
      const wavPath = join(dir, `audio-${quality}.wav`);
      const mp4Path = join(dir, `out-${quality}.mp4`);
      writeFileSync(wavPath, createSilenceWavPcm16(48_000, 48_000, 2));

      const session = openFfmpegMuxSession({
        widthPx,
        heightPx,
        fps,
        audioWavPath: wavPath,
        outputMp4Path: mp4Path,
        quality,
        ffmpegPath: "ffmpeg",
      });

      const frameA = makeSolidRgbaFrame(widthPx, heightPx, 15, 118, 110);
      const frameB = makeSolidRgbaFrame(widthPx, heightPx, 37, 99, 235);
      const holdFrames = totalFrames - 2;

      await session.writeFrame(frameA, 1);
      await session.writeFrame(frameB, holdFrames);
      await session.writeFrame(frameA, 1);
      await session.finish();

      // Verify +faststart moov < mdat via pure-JS MP4 box walker
      assertFaststartMoovBeforeMdat(mp4Path);

      // Verify full BT.709 + CFR + AAC metadata via ffprobe
      const probe = await probeMp4(mp4Path);
      expect(probe.video.codecName).toBe("h264");
      expect(probe.video.pixFmt).toBe("yuv420p");
      expect(probe.video.width).toBe(widthPx);
      expect(probe.video.height).toBe(heightPx);
      expect(probe.video.rFrameRate).toBe(`${fps}/1`);
      expect(probe.video.avgFrameRate).toBe(`${fps}/1`);
      expect(probe.video.nbReadFrames).toBe(totalFrames);
      expect(probe.video.colorPrimaries).toBe("bt709");
      expect(probe.video.colorTransfer).toBe("bt709");
      expect(probe.video.colorSpace).toBe("bt709");
      expect(probe.video.colorRange).toBe("tv");
      expect(probe.audio.codecName).toBe("aac");
      expect(probe.audio.sampleRate).toBe(48_000);
      expect(probe.audio.channels).toBe(2);
    }
  }, 20_000);

  it("maps missing FFmpeg to FFMPEG_NOT_FOUND and preserves exitCode + stderr without unhandled EPIPE on early FFmpeg exit", async () => {
    const dir = makeTempDir("f10-mux-errors-");
    const wavPath = join(dir, "silent.wav");
    writeFileSync(wavPath, createSilenceWavPcm16(48_000, 48_000, 2));

    // 1. Missing FFmpeg binary -> FFMPEG_NOT_FOUND
    const missingSession = openFfmpegMuxSession({
      widthPx: 64,
      heightPx: 64,
      fps: 15,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "missing.mp4"),
      quality: "draft",
      ffmpegPath: join(dir, "does-not-exist-ffmpeg"),
    });
    const frame = makeSolidRgbaFrame(64, 64, 128, 128, 128);
    let missingErr: unknown;
    try {
      await missingSession.writeFrame(frame, 1);
      await missingSession.finish();
    } catch (err: unknown) {
      missingErr = err;
    }
    expect(isVideoError(missingErr)).toBe(true);
    if (isVideoError(missingErr)) {
      expect(missingErr.code).toBe("FFMPEG_NOT_FOUND");
    }

    // 2. Fake early-exiting FFmpeg script (exit 42 mid-stream) -> zero unhandled EPIPE, abortSignal fires, FFMPEG_FAILED + exitCode 42 + stderr
    const fakeFfmpegPath = join(dir, "fake-ffmpeg.sh");
    writeFileSync(
      fakeFfmpegPath,
      `#!/bin/sh\necho "simulated mux failure on frame 1" >&2\nexit 42\n`,
      "utf8",
    );
    chmodSync(fakeFfmpegPath, 0o755);

    const bigFrame = makeSolidRgbaFrame(640, 360, 200, 100, 50); // ~921 KiB per frame to force pipe backpressure/EPIPE
    const failingSession = openFfmpegMuxSession({
      widthPx: 640,
      heightPx: 360,
      fps: 30,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "fail.mp4"),
      quality: "draft",
      ffmpegPath: fakeFfmpegPath,
    });

    let earlyErr: unknown;
    try {
      for (let i = 0; i < 40; i += 1) {
        await failingSession.writeFrame(bigFrame, 1);
      }
      await failingSession.finish();
    } catch (err: unknown) {
      earlyErr = err;
    }
    expect(failingSession.abortSignal.aborted).toBe(true);
    expect(isVideoError(earlyErr)).toBe(true);
    if (isVideoError(earlyErr)) {
      expect(earlyErr.code).toBe("FFMPEG_FAILED");
      expect(earlyErr.exitCode).toBe(42);
      expect(earlyErr.message).toContain("simulated mux failure on frame 1");
    }

    // 3. Upfront AbortSignal rejection & mid-stream AbortSignal teardown -> VIDEO_ABORTED,
    // while internal muxSession.abort() teardown stays FFMPEG_FAILED (Scenario 7)
    const preAborted = new AbortController();
    preAborted.abort(new Error("cancel before spawn"));
    let preErr: unknown;
    try {
      openFfmpegMuxSession({
        widthPx: 64,
        heightPx: 64,
        fps: 15,
        audioWavPath: wavPath,
        outputMp4Path: join(dir, "preabort.mp4"),
        quality: "draft",
        ffmpegPath: "ffmpeg",
        signal: preAborted.signal,
      });
    } catch (err: unknown) {
      preErr = err;
    }
    expect(isVideoError(preErr)).toBe(true);
    if (isVideoError(preErr)) {
      expect(preErr.code).toBe("VIDEO_ABORTED");
      expect(preErr.message).toContain("aborted by caller");
    }

    const slowFfmpegPath = join(dir, "slow-ffmpeg.sh");
    writeFileSync(slowFfmpegPath, `#!/bin/sh\nexec sleep 10\n`, "utf8");
    chmodSync(slowFfmpegPath, 0o755);

    const midController = new AbortController();
    const slowSession = openFfmpegMuxSession({
      widthPx: 64,
      heightPx: 64,
      fps: 15,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "midabort.mp4"),
      quality: "draft",
      ffmpegPath: slowFfmpegPath,
      signal: midController.signal,
    });
    setTimeout(() => {
      midController.abort(new Error("cancel mid-mux"));
    }, 30);

    let midErr: unknown;
    try {
      await slowSession.finish();
    } catch (err: unknown) {
      midErr = err;
    }
    expect(isVideoError(midErr)).toBe(true);
    if (isVideoError(midErr)) {
      expect(midErr.code).toBe("VIDEO_ABORTED");
      expect(midErr.message).toContain("aborted by caller");
    }
    expect(slowSession.abortSignal.aborted).toBe(true);

    // Internal session.abort() without caller AbortSignal stays FFMPEG_FAILED
    const internalAbortSession = openFfmpegMuxSession({
      widthPx: 64,
      heightPx: 64,
      fps: 15,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "internal-abort.mp4"),
      quality: "draft",
      ffmpegPath: slowFfmpegPath,
    });
    await internalAbortSession.abort();
    await expect(internalAbortSession.finish()).rejects.toMatchObject({
      name: "VideoError",
      code: "FFMPEG_FAILED",
    });

    // Caller abort racing with async spawn error (ENOENT) maps to VIDEO_ABORTED, not FFMPEG_NOT_FOUND
    const spawnAbortController = new AbortController();
    const spawnAbortReason = new Error("cancel during spawn");
    const spawnAbortSession = openFfmpegMuxSession({
      widthPx: 64,
      heightPx: 64,
      fps: 15,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "spawn-abort.mp4"),
      quality: "draft",
      ffmpegPath: join(dir, "nonexistent-ffmpeg-bin"),
      signal: spawnAbortController.signal,
    });
    spawnAbortController.abort(spawnAbortReason);

    let spawnAbortErr: unknown;
    try {
      await spawnAbortSession.finish();
    } catch (err: unknown) {
      spawnAbortErr = err;
    }
    expect(isVideoError(spawnAbortErr)).toBe(true);
    if (isVideoError(spawnAbortErr)) {
      expect(spawnAbortErr.code).toBe("VIDEO_ABORTED");
      expect(spawnAbortErr.cause).toBe(spawnAbortReason);
    }
  });

  it("rejects finish() with FFMPEG_FAILED when FFmpeg closes stdin prematurely and exits 0 after a delay (and preserves delayed non-zero exitCode + stderr)", async () => {
    const dir = makeTempDir("f10-mux-premature-stdin-");
    const wavPath = join(dir, "silent.wav");
    writeFileSync(wavPath, createSilenceWavPcm16(48_000, 48_000, 2));

    const bigFrame = makeSolidRgbaFrame(640, 360, 40, 120, 200);

    // 1. Premature stdin close + delayed exit 0 -> finish() MUST NOT mask as success
    const closeStdinExit0 = join(dir, "close-stdin-exit0.sh");
    writeFileSync(closeStdinExit0, `#!/bin/sh\nexec <&-\nsleep 0.12\nexit 0\n`, "utf8");
    chmodSync(closeStdinExit0, 0o755);

    const exit0Session = openFfmpegMuxSession({
      widthPx: 640,
      heightPx: 360,
      fps: 30,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "premature-exit0.mp4"),
      quality: "draft",
      ffmpegPath: closeStdinExit0,
    });

    const exit0Aborted = new Promise<void>((resolveAbort) => {
      if (exit0Session.abortSignal.aborted) {
        resolveAbort();
        return;
      }
      exit0Session.abortSignal.addEventListener("abort", () => resolveAbort(), { once: true });
    });

    const exit0WritePromise = exit0Session.writeFrame(bigFrame, 1).catch((err: unknown) => err);
    await exit0Aborted;

    let finishExit0Err: unknown;
    try {
      await exit0Session.finish();
    } catch (err: unknown) {
      finishExit0Err = err;
    }
    const writeExit0Err = await exit0WritePromise;

    expect(isVideoError(finishExit0Err)).toBe(true);
    if (isVideoError(finishExit0Err)) {
      expect(finishExit0Err.code).toBe("FFMPEG_FAILED");
      expect(finishExit0Err.exitCode).toBe(0);
    }
    expect(isVideoError(writeExit0Err)).toBe(true);
    if (isVideoError(writeExit0Err)) {
      expect(writeExit0Err.code).toBe("FFMPEG_FAILED");
    }

    // 2. Premature stdin close + delayed non-zero exit 42 + stderr -> finish() preserves exitCode 42 and stderr
    const closeStdinExit42 = join(dir, "close-stdin-exit42.sh");
    writeFileSync(
      closeStdinExit42,
      `#!/bin/sh\nexec <&-\necho "delayed fatal mux error" >&2\nsleep 0.08\nexit 42\n`,
      "utf8",
    );
    chmodSync(closeStdinExit42, 0o755);

    const exit42Session = openFfmpegMuxSession({
      widthPx: 640,
      heightPx: 360,
      fps: 30,
      audioWavPath: wavPath,
      outputMp4Path: join(dir, "premature-exit42.mp4"),
      quality: "draft",
      ffmpegPath: closeStdinExit42,
    });

    const exit42Aborted = new Promise<void>((resolveAbort) => {
      if (exit42Session.abortSignal.aborted) {
        resolveAbort();
        return;
      }
      exit42Session.abortSignal.addEventListener("abort", () => resolveAbort(), { once: true });
    });

    const exit42WritePromise = exit42Session.writeFrame(bigFrame, 1).catch((err: unknown) => err);
    await exit42Aborted;

    let finishExit42Err: unknown;
    try {
      await exit42Session.finish();
    } catch (err: unknown) {
      finishExit42Err = err;
    }
    await exit42WritePromise;

    expect(isVideoError(finishExit42Err)).toBe(true);
    if (isVideoError(finishExit42Err)) {
      expect(finishExit42Err.code).toBe("FFMPEG_FAILED");
      expect(finishExit42Err.exitCode).toBe(42);
      expect(finishExit42Err.message).toContain("delayed fatal mux error");
    }
  });

  it("emits H.264 -level 4.1 only within Level 4.1 macroblock/rate limits (omits for 1080p60 and 4K)", () => {
    const args1080p30 = buildFfmpegMuxArgs({
      widthPx: 1920,
      heightPx: 1080,
      fps: 30,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    const levelIdx = args1080p30.indexOf("-level");
    expect(levelIdx).toBeGreaterThanOrEqual(0);
    expect(args1080p30[levelIdx + 1]).toBe("4.1");

    const args1080p60 = buildFfmpegMuxArgs({
      widthPx: 1920,
      heightPx: 1080,
      fps: 60,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    expect(args1080p60).not.toContain("-level");

    const args4k30 = buildFfmpegMuxArgs({
      widthPx: 3840,
      heightPx: 2160,
      fps: 30,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    expect(args4k30).not.toContain("-level");

    // Exact per-axis Level 4.1 boundary: 4096x512 @ 30fps = 256x32 MB (8,192 MB/frame, 245,760 MB/s) fits.
    const argsExactBoundary = buildFfmpegMuxArgs({
      widthPx: 4096,
      heightPx: 512,
      fps: 30,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    const boundaryLevelIdx = argsExactBoundary.indexOf("-level");
    expect(boundaryLevelIdx).toBeGreaterThanOrEqual(0);
    expect(argsExactBoundary[boundaryLevelIdx + 1]).toBe("4.1");

    // Ultra-wide / ultra-tall canvases exceeding 256 MB (4,096 px) per axis must omit -level 4.1.
    const argsUltraWide = buildFfmpegMuxArgs({
      widthPx: 4200,
      heightPx: 300,
      fps: 30,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    expect(argsUltraWide).not.toContain("-level");

    const argsUltraTall = buildFfmpegMuxArgs({
      widthPx: 300,
      heightPx: 4200,
      fps: 30,
      audioWavPath: "/tmp/a.wav",
      outputMp4Path: "/tmp/out.mp4",
      quality: "final",
      ffmpegPath: "ffmpeg",
    });
    expect(argsUltraTall).not.toContain("-level");
  });
});
