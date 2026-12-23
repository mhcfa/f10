import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import type { PathLike } from "node:fs";
import type * as FsPromises from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it, vi } from "vitest";

interface FsHooks {
  onStat?: (path: PathLike) => void;
  onReadFile?: (path: Parameters<typeof FsPromises.readFile>[0], options: unknown) => void;
  onAccess?: (path: PathLike, mode: number | undefined) => void;
}

const fsHooks = vi.hoisted((): FsHooks => ({}));

vi.mock("node:fs/promises", async (importOriginal) => {
  const actual = await importOriginal<typeof FsPromises>();
  return {
    ...actual,
    stat: (path: PathLike, opts?: Parameters<typeof actual.stat>[1]) => {
      fsHooks.onStat?.(path);
      return opts === undefined ? actual.stat(path) : actual.stat(path, opts);
    },
    readFile: (
      path: Parameters<typeof actual.readFile>[0],
      opts?: Parameters<typeof actual.readFile>[1],
    ) => {
      fsHooks.onReadFile?.(path, opts);
      return opts === undefined ? actual.readFile(path) : actual.readFile(path, opts);
    },
    access: (path: PathLike, mode?: number) => {
      fsHooks.onAccess?.(path, mode);
      return actual.access(path, mode);
    },
  };
});

import { F10Error } from "../../src/errors.js";
import { resolveNormalizedStoryboardBeatAudio } from "../../src/node/video/beat-audio.js";
import { isVideoError } from "../../src/node/video/errors.js";
import { assertMusicFileReadable } from "../../src/node/video/music.js";
import { createSilenceWavPcm16, encodeWavFloat32 } from "../../src/node/video/wav.js";
import { beat, scene, storyboard } from "../../src/video/builders.js";
import { encodeWavPcm16 } from "./wav-helpers.js";

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

function makeToneWav(
  sampleRate: number,
  durationSec: number,
  channels: 1 | 2 = 1,
  freqHz = 440,
): Uint8Array {
  const frames = Math.round(sampleRate * durationSec);
  const samples = new Float32Array(frames * channels);
  for (let f = 0; f < frames; f += 1) {
    const s = Math.sin((2 * Math.PI * freqHz * f) / sampleRate) * 0.25;
    for (let c = 0; c < channels; c += 1) {
      samples[f * channels + c] = s;
    }
  }
  return encodeWavPcm16(samples, sampleRate, channels);
}

function makeNonFiniteFloatWav(): Uint8Array {
  const base = encodeWavFloat32(new Float32Array([0.1, 0.2]), 24_000, 1);
  new DataView(base.buffer, base.byteOffset, base.byteLength).setFloat32(44, Number.NaN, true);
  return base;
}

afterEach(() => {
  fsHooks.onStat = undefined;
  fsHooks.onReadFile = undefined;
  fsHooks.onAccess = undefined;
  vi.restoreAllMocks();
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

describe("beat-audio.ts: local beat WAV loader, deduplication, errors, and AbortSignal (Scenarios 3, 4, 7)", () => {
  it("loads relative WAV clips WYSIWYG, preserves float32/PCM16 metadata, counts audio vs silent beats, and deduplicates identical resolved paths in one call", async () => {
    const dir = makeTempDir("f10-beat-audio-ok-");
    mkdirSync(join(dir, "audio"), { recursive: true });

    const wavA = makeToneWav(24_000, 1.25, 1, 440);
    const wavB = encodeWavFloat32(new Float32Array(48_000 * 2).fill(0.1), 48_000, 2);
    const pathA = join(dir, "audio", "a.wav");
    const pathB = join(dir, "audio", "b.wav");
    writeFileSync(pathA, wavA);
    writeFileSync(pathB, wavB);

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b-a1", audioFile: "audio/a.wav", caption: "First audio beat." }),
            beat({ id: "b-silent", durationSec: 1.5, caption: "Timed silent beat." }),
            beat({ id: "b-pause", pauseAfter: 0.5 }),
          ],
        }),
        scene({
          pageId: "p2",
          beats: [
            // References the exact same file via a normalized-equivalent relative path
            beat({ id: "b-a2", audioFile: "./audio/a.wav", caption: "Reused audio beat." }),
            beat({ id: "b-b", audioFile: "audio/b.wav", caption: "Float32 stereo beat." }),
          ],
        }),
      ],
    });

    const resolved = await resolveNormalizedStoryboardBeatAudio(sb, { baseDir: dir });

    expect(resolved.stats).toEqual({
      totalBeats: 5,
      audioBeats: 3,
      silentBeats: 2,
    });
    expect([...resolved.clips.keys()]).toEqual(["b-a1", "b-a2", "b-b"]);
    expect([...resolved.beatDurations.entries()]).toEqual([
      ["b-a1", 1.25],
      ["b-a2", 1.25],
      ["b-b", 1.0],
    ]);

    const clipA1 = resolved.clips.get("b-a1");
    const clipA2 = resolved.clips.get("b-a2");
    const clipB = resolved.clips.get("b-b");
    expect(clipA1).toBeDefined();
    expect(clipA2).toBeDefined();
    expect(clipB).toBeDefined();

    // WYSIWYG byte parity & deduplicated Uint8Array sharing within one call
    expect(clipA1?.wavPath).toBe(pathA);
    expect(clipA2?.wavPath).toBe(pathA);
    expect(clipA1 !== undefined && Buffer.compare(clipA1.wavBytes, wavA) === 0).toBe(true);
    expect(clipA2?.wavBytes).toBe(clipA1?.wavBytes);
    expect(clipA1?.sampleRate).toBe(24_000);
    expect(clipA1?.channels).toBe(1);
    expect(clipA1?.frameCount).toBe(30_000);
    expect(clipA1?.sceneIndex).toBe(0);
    expect(clipA1?.beatIndex).toBe(0);
    expect(clipA2?.sceneIndex).toBe(1);
    expect(clipA2?.beatIndex).toBe(0);

    expect(clipB?.wavPath).toBe(pathB);
    expect(clipB !== undefined && Buffer.compare(clipB.wavBytes, wavB) === 0).toBe(true);
    expect(clipB?.sampleRate).toBe(48_000);
    expect(clipB?.channels).toBe(2);
    expect(clipB?.frameCount).toBe(48_000);
  });

  it("rejects missing files, directories, corrupt headers, and non-finite float32 WAVs with beatKey in deterministic storyboard order (Scenario 4)", async () => {
    const dir = makeTempDir("f10-beat-audio-err-");
    const subDir = join(dir, "audio-dir");
    mkdirSync(subDir, { recursive: true });
    writeFileSync(join(dir, "valid.wav"), createSilenceWavPcm16(24_000, 24_000, 1));
    writeFileSync(join(dir, "corrupt.wav"), "not a riff wav file", "utf8");
    writeFileSync(join(dir, "nan-float.wav"), makeNonFiniteFloatWav());

    // 1. Missing file -> AUDIO_FILE_NOT_FOUND with beatKey (first failing beat in storyboard order)
    const missingSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "ok-beat", audioFile: "valid.wav" }),
            beat({ id: "missing-beat", audioFile: "does-not-exist.wav" }),
            beat({ id: "later-missing", audioFile: "also-missing.wav" }),
          ],
        }),
      ],
    });
    let missingErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(missingSb, { baseDir: dir });
    } catch (err: unknown) {
      missingErr = err;
    }
    expect(isVideoError(missingErr)).toBe(true);
    if (isVideoError(missingErr)) {
      expect(missingErr.code).toBe("AUDIO_FILE_NOT_FOUND");
      expect(missingErr.beatKey).toBe("missing-beat");
    }

    // 2. Directory path -> AUDIO_FILE_NOT_FOUND with beatKey (parity with music.ts stat().isFile())
    const dirSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "dir-beat", audioFile: "audio-dir" })],
        }),
      ],
    });
    let dirErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(dirSb, { baseDir: dir });
    } catch (err: unknown) {
      dirErr = err;
    }
    expect(isVideoError(dirErr)).toBe(true);
    if (isVideoError(dirErr)) {
      expect(dirErr.code).toBe("AUDIO_FILE_NOT_FOUND");
      expect(dirErr.beatKey).toBe("dir-beat");
    }

    // 3. Malformed header WAV -> INVALID_WAV with beatKey
    const corruptSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "corrupt-beat", audioFile: "corrupt.wav" })],
        }),
      ],
    });
    let corruptErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(corruptSb, { baseDir: dir });
    } catch (err: unknown) {
      corruptErr = err;
    }
    expect(isVideoError(corruptErr)).toBe(true);
    if (isVideoError(corruptErr)) {
      expect(corruptErr.code).toBe("INVALID_WAV");
      expect(corruptErr.beatKey).toBe("corrupt-beat");
    }

    // 4. Non-finite float32 sample WAV -> INVALID_WAV with beatKey
    const nanSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "nan-beat", audioFile: "nan-float.wav" })],
        }),
      ],
    });
    let nanErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(nanSb, { baseDir: dir });
    } catch (err: unknown) {
      nanErr = err;
    }
    expect(isVideoError(nanErr)).toBe(true);
    if (isVideoError(nanErr)) {
      expect(nanErr.code).toBe("INVALID_WAV");
      expect(nanErr.beatKey).toBe("nan-beat");
    }

    // 5. Invalid options fail fast with F10Error("INVALID_VALUE")
    await expect(
      Reflect.apply(resolveNormalizedStoryboardBeatAudio, undefined, [
        missingSb,
        { unknownOpt: true },
      ]),
    ).rejects.toBeInstanceOf(F10Error);
    await expect(
      Reflect.apply(resolveNormalizedStoryboardBeatAudio, undefined, [
        missingSb,
        { signal: "not-a-signal" },
      ]),
    ).rejects.toBeInstanceOf(F10Error);
  });

  it("maps pre-aborted and in-flight AbortSignal cancellations strictly to VIDEO_ABORTED (never AUDIO_FILE_NOT_FOUND) (Scenario 7)", async () => {
    const dir = makeTempDir("f10-beat-audio-abort-");
    writeFileSync(join(dir, "a.wav"), createSilenceWavPcm16(24_000, 24_000, 1));

    // Pre-aborted signal rejects with VIDEO_ABORTED even when audioFile does not exist
    const sbMissing = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "b0", audioFile: "missing.wav" })],
        }),
      ],
    });
    const preAborted = new AbortController();
    const reason = new Error("caller aborted upfront");
    preAborted.abort(reason);

    let preErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(sbMissing, {
        baseDir: dir,
        signal: preAborted.signal,
      });
    } catch (err: unknown) {
      preErr = err;
    }
    expect(isVideoError(preErr)).toBe(true);
    if (isVideoError(preErr)) {
      expect(preErr.code).toBe("VIDEO_ABORTED");
      expect(preErr.cause).toBe(reason);
    }

    // Abort triggered after stat succeeds, on readFile entry: real readFile(wavPath, { signal })
    // receives the caller signal, rejects with ABORT_ERR, and maps to VIDEO_ABORTED (never AUDIO_FILE_NOT_FOUND)
    const clipWavPath = join(dir, "clip.wav");
    writeFileSync(clipWavPath, createSilenceWavPcm16(240, 24_000, 1));
    const sbClip = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b1", audioFile: "clip.wav" }),
            beat({ id: "b2", audioFile: "a.wav" }),
          ],
        }),
      ],
    });
    const controller = new AbortController();
    const readAbortReason = new Error("abort during readFile");
    let statCalls = 0;
    let readFileCalls = 0;
    let receivedSignal: unknown;

    fsHooks.onStat = () => {
      statCalls += 1;
    };
    fsHooks.onReadFile = (_path, opts) => {
      readFileCalls += 1;
      receivedSignal =
        typeof opts === "object" && opts !== null ? Reflect.get(opts, "signal") : undefined;
      controller.abort(readAbortReason);
    };

    let midErr: unknown;
    try {
      await resolveNormalizedStoryboardBeatAudio(sbClip, {
        baseDir: dir,
        signal: controller.signal,
      });
    } catch (err: unknown) {
      midErr = err;
    }
    expect(statCalls).toBe(1);
    expect(readFileCalls).toBe(1);
    expect(receivedSignal).toBe(controller.signal);
    expect(isVideoError(midErr)).toBe(true);
    if (isVideoError(midErr)) {
      expect(midErr.code).toBe("VIDEO_ABORTED");
      expect(midErr.cause).toBe(readAbortReason);
    }
  });

  it("maps pre-aborted and in-flight AbortSignal cancellations in assertMusicFileReadable() to VIDEO_ABORTED with preserved cause (Scenario 7)", async () => {
    const dir = makeTempDir("f10-music-abort-");
    const existingBed = join(dir, "bed.mp3");
    const missingBed = join(dir, "missing.mp3");
    writeFileSync(existingBed, new Uint8Array([0x49, 0x44, 0x33, 0x03, 0x00]));

    // (a) Pre-aborted signal against a missing path -> VIDEO_ABORTED with preserved cause (0 stat/access calls, NOT AUDIO_FILE_NOT_FOUND)
    {
      let statCalls = 0;
      let accessCalls = 0;
      fsHooks.onStat = () => {
        statCalls += 1;
      };
      fsHooks.onAccess = () => {
        accessCalls += 1;
      };

      const preAborted = new AbortController();
      const preReason = new Error("music pre-aborted");
      preAborted.abort(preReason);

      let caught: unknown;
      try {
        await assertMusicFileReadable(missingBed, preAborted.signal);
      } catch (err: unknown) {
        caught = err;
      }
      expect(statCalls).toBe(0);
      expect(accessCalls).toBe(0);
      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("VIDEO_ABORTED");
        expect(caught.cause).toBe(preReason);
      }
    }

    // (b) In-flight abort during stat on an existing file -> VIDEO_ABORTED before access() is called
    {
      let statCalls = 0;
      let accessCalls = 0;
      const controller = new AbortController();
      const statReason = new Error("music aborted during stat");
      fsHooks.onStat = () => {
        statCalls += 1;
        controller.abort(statReason);
      };
      fsHooks.onAccess = () => {
        accessCalls += 1;
      };

      let caught: unknown;
      try {
        await assertMusicFileReadable(existingBed, controller.signal);
      } catch (err: unknown) {
        caught = err;
      }
      expect(statCalls).toBe(1);
      expect(accessCalls).toBe(0);
      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("VIDEO_ABORTED");
        expect(caught.cause).toBe(statReason);
      }
    }

    // (c) In-flight abort during access after stat succeeds -> VIDEO_ABORTED with preserved cause
    {
      let statCalls = 0;
      let accessCalls = 0;
      const controller = new AbortController();
      const accessReason = new Error("music aborted during access");
      fsHooks.onStat = () => {
        statCalls += 1;
      };
      fsHooks.onAccess = () => {
        accessCalls += 1;
        controller.abort(accessReason);
      };

      let caught: unknown;
      try {
        await assertMusicFileReadable(existingBed, controller.signal);
      } catch (err: unknown) {
        caught = err;
      }
      expect(statCalls).toBe(1);
      expect(accessCalls).toBe(1);
      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("VIDEO_ABORTED");
        expect(caught.cause).toBe(accessReason);
      }
    }

    // (d) In-flight abort during failing stat on a missing path -> catch branch maps to VIDEO_ABORTED (NOT AUDIO_FILE_NOT_FOUND)
    {
      let statCalls = 0;
      let accessCalls = 0;
      const controller = new AbortController();
      const catchReason = new Error("music aborted during failing stat");
      fsHooks.onStat = () => {
        statCalls += 1;
        controller.abort(catchReason);
      };
      fsHooks.onAccess = () => {
        accessCalls += 1;
      };

      let caught: unknown;
      try {
        await assertMusicFileReadable(missingBed, controller.signal);
      } catch (err: unknown) {
        caught = err;
      }
      expect(statCalls).toBe(1);
      expect(accessCalls).toBe(0);
      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("VIDEO_ABORTED");
        expect(caught.cause).toBe(catchReason);
      }
    }
  });
});
