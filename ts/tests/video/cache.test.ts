import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import type * as FsPromisesModule from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, describe, expect, it, vi } from "vitest";

const fsHooks = vi.hoisted(() => ({
  beforeLink: undefined as (() => void | Promise<void>) | undefined,
}));

vi.mock("node:fs/promises", async (importOriginal) => {
  const actual = await importOriginal<typeof FsPromisesModule>();
  return {
    ...actual,
    link: async (...args: Parameters<typeof actual.link>): ReturnType<typeof actual.link> => {
      if (fsHooks.beforeLink !== undefined) {
        await fsHooks.beforeLink();
      }
      return await actual.link(...args);
    },
  };
});

import { F10Error } from "../../src/errors.js";
import {
  DEFAULT_TTS_CACHE_SUBDIR,
  TTS_CACHE_METADATA_CHUNK_ID,
  computeTtsCacheKey,
  resolveStoryboardAudio,
} from "../../src/node/video/cache.js";
import type { TtsProgressEvent } from "../../src/node/video/cache.js";
import { VideoError, isVideoError } from "../../src/node/video/errors.js";
import { DEFAULT_OPENAI_BASE_URL, DEFAULT_OPENAI_TTS_MODEL } from "../../src/node/video/tts.js";
import type { FetchLike, TtsSynthesizer } from "../../src/node/video/tts.js";
import {
  appendWavChunk,
  encodeWavPcm16,
  parseWavHeaderWithChunk,
} from "../../src/node/video/wav.js";
import { beat, scene, storyboard } from "../../src/video/builders.js";
import { DEFAULT_GEMINI_TTS_MODEL } from "../../src/video/spec.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_CACHE_URL = pathToFileURL(resolve(REPO_ROOT, "dist/node/video/cache.js")).href;
const DIST_WAV_URL = pathToFileURL(resolve(REPO_ROOT, "dist/node/video/wav.js")).href;
const DIST_VIDEO_URL = pathToFileURL(resolve(REPO_ROOT, "dist/video/index.js")).href;

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

afterEach(() => {
  fsHooks.beforeLink = undefined;
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

function makePaddedSpeechWav(sampleRate: number, speechSec: number, padSec = 0.2): Uint8Array {
  const lead = Math.round(padSec * sampleRate);
  const speech = Math.round(speechSec * sampleRate);
  const trail = Math.round(padSec * sampleRate);
  const samples = new Float32Array(lead + speech + trail);
  const amp = 10 ** (-20 / 20) * Math.SQRT2;
  for (let i = 0; i < speech; i += 1) {
    samples[lead + i] = Math.sin((2 * Math.PI * 440 * i) / sampleRate) * amp;
  }
  return encodeWavPcm16(samples, sampleRate, 1);
}

function makeContinuityStoryboard(s0b1Text: string) {
  return storyboard({
    voice: { provider: "elevenlabs", voiceId: "el-voice", continuity: true },
    scenes: [
      scene({
        pageId: "p1",
        beats: [
          beat({ id: "s0b0", caption: "Scene zero start." }),
          beat({ id: "s0b1", caption: s0b1Text }),
          beat({ id: "s0b2", caption: "Scene zero end." }),
        ],
      }),
      scene({
        pageId: "p2",
        beats: [
          beat({ id: "s1b0", caption: "Scene one start." }),
          beat({ id: "s1b1", caption: "Scene one end." }),
        ],
      }),
    ],
  });
}

describe("Scenario 5: Content-hash cache determinism, atomic writes, bounded concurrency, deduplication, and --offline", () => {
  it("computes deterministic SHA-256 keys folding resolved defaults and trim profiles while excluding secrets", () => {
    const hDefault = computeTtsCacheKey({
      voice: { provider: "gemini", voiceId: "Kore" },
      normalizedSpokenText: "Hello world.",
    });
    const hExplicit = computeTtsCacheKey({
      voice: {
        provider: "gemini",
        model: DEFAULT_GEMINI_TTS_MODEL,
        voiceId: "Kore",
        speed: 1.0,
      },
      normalizedSpokenText: "Hello world.",
      trim: true,
    });
    expect(hDefault).toMatch(/^[0-9a-f]{64}$/);
    expect(hDefault).toBe(hExplicit);

    // Non-boolean trim (including plain objects) fails fast with INVALID_VALUE
    for (const badTrim of [{}, { thresholdDbfs: -42 }, "true", 1]) {
      expect(() => {
        Reflect.apply(computeTtsCacheKey, undefined, [
          {
            voice: { provider: "gemini", voiceId: "Kore" },
            normalizedSpokenText: "Hello world.",
            trim: badTrim,
          },
        ]);
      }).toThrowError(F10Error);
    }

    // OpenAI trailing slash & default model normalization
    const hOai1 = computeTtsCacheKey({
      voice: { provider: "openai", voiceId: "alloy" },
      normalizedSpokenText: "Test",
    });
    const hOai2 = computeTtsCacheKey({
      voice: {
        provider: "openai",
        model: DEFAULT_OPENAI_TTS_MODEL,
        voiceId: "alloy",
        baseUrl: `${DEFAULT_OPENAI_BASE_URL}/`,
      },
      normalizedSpokenText: "Test",
    });
    expect(hOai1).toBe(hOai2);

    // trim: false changes hash
    const hNoTrim = computeTtsCacheKey({
      voice: { provider: "gemini", voiceId: "Kore" },
      normalizedSpokenText: "Hello world.",
      trim: false,
    });
    expect(hNoTrim).not.toBe(hDefault);

    // ElevenLabs continuity folds neighbors only when continuity: true
    const hElNoCont1 = computeTtsCacheKey({
      voice: { provider: "elevenlabs", voiceId: "v1" },
      normalizedSpokenText: "Mid",
      previousText: "A",
    });
    const hElNoCont2 = computeTtsCacheKey({
      voice: { provider: "elevenlabs", voiceId: "v1" },
      normalizedSpokenText: "Mid",
      previousText: "B",
    });
    expect(hElNoCont1).toBe(hElNoCont2);

    const hElCont1 = computeTtsCacheKey({
      voice: { provider: "elevenlabs", voiceId: "v1", continuity: true },
      normalizedSpokenText: "Mid",
      previousText: "A",
    });
    const hElCont2 = computeTtsCacheKey({
      voice: { provider: "elevenlabs", voiceId: "v1", continuity: true },
      normalizedSpokenText: "Mid",
      previousText: "B",
    });
    expect(hElCont1).not.toBe(hElCont2);

    // Control character in VoiceSpec.voiceId rejected uniformly via normalizeVoiceSpec
    expect(() =>
      computeTtsCacheKey({
        voice: { provider: "gemini", voiceId: "Kore\x00bad" },
        normalizedSpokenText: "Hello",
      }),
    ).toThrowError(F10Error);
  });

  it("deduplicates duplicate spoken beats in-flight, enforces bounded concurrency, writes clean sidecars without secrets, and serves warm hits with 0 fetch calls", async () => {
    const workDir = makeTempDir("f10-cache-dedup-");
    const secretKey = "sk-secret-must-not-appear-in-cache";

    const sb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b1", caption: "Repeated line." }),
            beat({ id: "b2", caption: "Unique alpha." }),
            beat({ id: "b3", caption: "Repeated line." }), // identical spoken text -> deduped
            beat({ id: "b4", caption: "Unique beta." }),
            beat({ id: "b5", caption: "Unique gamma." }),
            beat({ id: "b6", caption: "Silent visual", say: "", durationSec: 1.5 }),
          ],
        }),
      ],
    });

    let fetchCalls = 0;
    let inFlight = 0;
    let peakInFlight = 0;

    const mockFetch: FetchLike = async (_url, init) => {
      fetchCalls += 1;
      inFlight += 1;
      if (inFlight > peakInFlight) {
        peakInFlight = inFlight;
      }
      await new Promise((r) => setTimeout(r, 15));
      inFlight -= 1;
      const bodyStr = typeof init?.body === "string" ? init.body : "";
      const dur = bodyStr.includes("alpha") ? 0.35 : 0.25;
      return new Response(makePaddedSpeechWav(24_000, dur, 0.2), {
        status: 200,
        headers: { "content-type": "audio/wav" },
      });
    };

    const progressCold: TtsProgressEvent[] = [];
    const cold = await resolveStoryboardAudio(sb, {
      baseDir: workDir,
      concurrency: 2,
      ttsOptions: { fetch: mockFetch, apiKey: secretKey },
      onProgress: (ev) => {
        progressCold.push(ev);
      },
    });

    expect(fetchCalls).toBe(4); // 5 audio beats, 2 share identical text => 4 unique cold calls
    expect(peakInFlight).toBeLessThanOrEqual(2);
    expect(cold.cacheDir).toBe(join(workDir, DEFAULT_TTS_CACHE_SUBDIR));
    expect(cold.stats).toEqual({
      totalBeats: 6,
      audioBeats: 5,
      silentBeats: 1,
      cacheHits: 1, // b3 deduplicated against b1
      synthesized: 4,
      prerecorded: 0,
    });
    expect(cold.clips.get("b1")?.source).toBe("synthesized");
    expect(cold.clips.get("b3")?.source).toBe("cache");
    expect(cold.clips.get("b1")?.hash).toBe(cold.clips.get("b3")?.hash);
    expect(cold.beatDurations.get("b1")).toBe(cold.beatDurations.get("b3"));
    expect(cold.beatDurations.has("b6")).toBe(false);

    // Check progress events include synthesizing/synthesized for b1 and cache-hit for b3
    expect(progressCold.some((e) => e.beatKey === "b1" && e.status === "synthesizing")).toBe(true);
    expect(progressCold.some((e) => e.beatKey === "b1" && e.status === "synthesized")).toBe(true);
    expect(progressCold.some((e) => e.beatKey === "b3" && e.status === "cache-hit")).toBe(true);

    // Verify cache contains only self-describing `.wav` files (zero `.tmp-`, `.json`, `.lock`, `.reap`)
    // and zero API key leaks inside embedded `f10m` metadata chunks.
    const cacheFiles = readdirSync(cold.cacheDir);
    expect(cacheFiles.length).toBe(4);
    expect(cacheFiles.every((f) => f.endsWith(".wav"))).toBe(true);
    for (const file of cacheFiles) {
      const rawBuf = readFileSync(join(cold.cacheDir, file));
      const parsed = parseWavHeaderWithChunk(
        new Uint8Array(rawBuf.buffer, rawBuf.byteOffset, rawBuf.byteLength),
        TTS_CACHE_METADATA_CHUNK_ID,
        { allowStreamingSentinel: false },
      );
      expect(parsed.chunk).toBeDefined();
      const metaText = Buffer.from(parsed.chunk ?? new Uint8Array()).toString("utf8");
      expect(metaText).not.toContain(secretKey);
    }

    // Warm run performs 0 fetch calls and returns identical post-trim beatDurations
    let warmFetchCalls = 0;
    const warm = await resolveStoryboardAudio(sb, {
      baseDir: workDir,
      offline: true,
      ttsOptions: {
        fetch: () => {
          warmFetchCalls += 1;
          return Promise.reject(new Error("must not call fetch on warm cache"));
        },
      },
    });
    expect(warmFetchCalls).toBe(0);
    expect(warm.stats).toEqual({
      totalBeats: 6,
      audioBeats: 5,
      silentBeats: 1,
      cacheHits: 5,
      synthesized: 0,
      prerecorded: 0,
    });
    expect([...warm.beatDurations.entries()]).toEqual([...cold.beatDurations.entries()]);
  });

  it("invalidates only edited beat + immediate same-scene neighbors under ElevenLabs continuity: true without crossing scene boundaries", async () => {
    const workDir = makeTempDir("f10-cache-el-");
    const rawPcm = makePaddedSpeechWav(24_000, 0.25, 0.15).subarray(44);

    let calls = 0;
    const mockFetch: FetchLike = () => {
      calls += 1;
      return Promise.resolve(
        new Response(rawPcm, { status: 200, headers: { "content-type": "audio/pcm" } }),
      );
    };

    const run1 = await resolveStoryboardAudio(makeContinuityStoryboard("Original middle."), {
      baseDir: workDir,
      ttsOptions: { fetch: mockFetch, apiKey: "el-key" },
    });
    expect(calls).toBe(5);

    // Edit s0b1 -> s0b0 (next_text changed), s0b1 (text changed), s0b2 (previous_text changed) invalidate;
    // Scene 1 (s1b0, s1b1) stays 100% cached!
    calls = 0;
    const run2 = await resolveStoryboardAudio(makeContinuityStoryboard("Edited middle."), {
      baseDir: workDir,
      ttsOptions: { fetch: mockFetch, apiKey: "el-key" },
    });
    expect(calls).toBe(3);
    expect(run2.stats.synthesized).toBe(3);
    expect(run2.stats.cacheHits).toBe(2);
    expect(run2.clips.get("s1b0")?.source).toBe("cache");
    expect(run2.clips.get("s1b1")?.source).toBe("cache");
    expect(run2.clips.get("s1b0")?.hash).toBe(run1.clips.get("s1b0")?.hash);

    // Offline mode fails fast on a new edit with 0 fetch calls
    let offlineCalls = 0;
    await expect(
      resolveStoryboardAudio(makeContinuityStoryboard("Uncached offline edit."), {
        baseDir: workDir,
        offline: true,
        ttsOptions: {
          fetch: () => {
            offlineCalls += 1;
            return Promise.reject(new Error("no network"));
          },
        },
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_MISS",
      provider: "elevenlabs",
    });
    expect(offlineCalls).toBe(0);
  });

  it("throws TTS_CACHE_CORRUPT on missing f10m chunk, invalid metadata JSON/UTF-8, duplicate chunk, header mismatch, or corrupt WAV", async () => {
    const workDir = makeTempDir("f10-cache-corrupt-");
    const sb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "b0", caption: "Integrity check." })] })],
    });

    const first = await resolveStoryboardAudio(sb, {
      baseDir: workDir,
      ttsOptions: {
        apiKey: "k",
        fetch: () =>
          Promise.resolve(
            new Response(makePaddedSpeechWav(24_000, 0.2, 0.1), {
              status: 200,
              headers: { "content-type": "audio/wav" },
            }),
          ),
      },
    });
    const hash = first.clips.get("b0")?.hash;
    expect(hash).toBeDefined();
    if (hash === undefined) return;

    const wavPath = join(first.cacheDir, `${hash}.wav`);
    const origBuf = readFileSync(wavPath);
    const origBytes = new Uint8Array(origBuf.buffer, origBuf.byteOffset, origBuf.byteLength);
    const origParsed = parseWavHeaderWithChunk(origBytes, TTS_CACHE_METADATA_CHUNK_ID, {
      allowStreamingSentinel: false,
    });
    expect(origParsed.chunk).toBeDefined();
    const origMetaJson = Buffer.from(origParsed.chunk ?? new Uint8Array()).toString("utf8");
    const baseWav = makePaddedSpeechWav(24_000, 0.2, 0);

    // Cached single-file `.wav` with embedded `f10m` chunk decodes cleanly in real FFmpeg
    const ffCheck = spawnSync(
      "ffmpeg",
      ["-hide_banner", "-nostats", "-loglevel", "error", "-i", wavPath, "-f", "null", "-"],
      { encoding: "utf8" },
    );
    expect(ffCheck.status, ffCheck.stderr).toBe(0);

    // 1. Plain WAV missing `f10m` metadata chunk
    writeFileSync(wavPath, baseWav);
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 2. Corrupt JSON inside `f10m` chunk
    writeFileSync(
      wavPath,
      appendWavChunk(baseWav, TTS_CACHE_METADATA_CHUNK_ID, Buffer.from("{not-json", "utf8")),
    );
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 3. Invalid UTF-8 bytes inside `f10m` chunk
    writeFileSync(
      wavPath,
      appendWavChunk(baseWav, TTS_CACHE_METADATA_CHUNK_ID, new Uint8Array([0xff, 0xfe, 0x80])),
    );
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 4. Metadata frameCount mismatch against WAV header
    const parsedMeta: unknown = JSON.parse(origMetaJson);
    if (typeof parsedMeta === "object" && parsedMeta !== null) {
      writeFileSync(
        wavPath,
        appendWavChunk(
          baseWav,
          TTS_CACHE_METADATA_CHUNK_ID,
          Buffer.from(JSON.stringify({ ...parsedMeta, frameCount: 999_999 }), "utf8"),
        ),
      );
    }
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 5. Duplicate `f10m` chunk inside raw RIFF container
    const metaBuf = Buffer.from(origMetaJson, "utf8");
    const pad = metaBuf.byteLength % 2;
    const extraChunk = new Uint8Array(8 + metaBuf.byteLength + pad);
    extraChunk.set(Buffer.from(TTS_CACHE_METADATA_CHUNK_ID, "ascii"), 0);
    new DataView(extraChunk.buffer).setUint32(4, metaBuf.byteLength, true);
    extraChunk.set(metaBuf, 8);
    const dupWav = new Uint8Array(origBytes.byteLength + extraChunk.byteLength);
    dupWav.set(origBytes, 0);
    dupWav.set(extraChunk, origBytes.byteLength);
    new DataView(dupWav.buffer).setUint32(4, dupWav.byteLength - 8, true);
    writeFileSync(wavPath, dupWav);
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 6. Corrupt/truncated WAV file
    writeFileSync(wavPath, new Uint8Array([1, 2, 3, 4]));
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });
  });

  it("reads prerecorded WAVs fresh from disk without creating .f10-cache/tts and handles voice: undefined", async () => {
    const workDir = makeTempDir("f10-cache-prerec-");
    const wav1 = makePaddedSpeechWav(24_000, 0.2, 0.05);
    const wav2 = makePaddedSpeechWav(24_000, 0.5, 0.05);
    const filePath = join(workDir, "b0.wav");
    writeFileSync(filePath, wav1);

    const sb = storyboard({
      voice: { provider: "prerecorded" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "b0", caption: "Spoken line" }),
            beat({ id: "b1", caption: "Muted caption", say: "", durationSec: 1.0 }),
          ],
        }),
      ],
    });

    const r1 = await resolveStoryboardAudio(sb, { baseDir: workDir, offline: true });
    expect(existsSync(join(workDir, DEFAULT_TTS_CACHE_SUBDIR))).toBe(false);
    expect(r1.stats).toEqual({
      totalBeats: 2,
      audioBeats: 1,
      silentBeats: 1,
      cacheHits: 0,
      synthesized: 0,
      prerecorded: 1,
    });
    const c1 = r1.clips.get("b0");
    expect(c1?.source).toBe("prerecorded");
    expect(Object.hasOwn(c1 ?? {}, "hash")).toBe(false);
    expect(c1?.durationSec).toBeCloseTo(0.3, 4);

    // Overwrite on-disk WAV -> immediate reflection on next call (even under offline: true!)
    writeFileSync(filePath, wav2);
    const r2 = await resolveStoryboardAudio(sb, { baseDir: workDir, offline: true });
    expect(r2.clips.get("b0")?.durationSec).toBeCloseTo(0.6, 4);

    // voice: undefined with silent visual beat
    const silentSb = storyboard({
      scenes: [
        scene({ pageId: "p1", beats: [beat({ id: "s0", caption: "Silent", durationSec: 2 })] }),
      ],
    });
    const rSilent = await resolveStoryboardAudio(silentSb, { baseDir: workDir });
    expect(rSilent.stats.silentBeats).toBe(1);
    expect(rSilent.stats.audioBeats).toBe(0);
    expect(existsSync(join(workDir, DEFAULT_TTS_CACHE_SUBDIR))).toBe(false);

    // Rejects invalid concurrency & duplicate computed beatKey
    await expect(
      resolveStoryboardAudio(silentSb, { baseDir: workDir, concurrency: 0 }),
    ).rejects.toBeInstanceOf(F10Error);

    // Raw un-normalized StoryboardSpec with computed beatKey collision still rejects in resolveStoryboardAudio
    const dupKeySb = {
      scenes: [
        {
          pageId: "p1",
          beats: [
            { id: "scene-0.beat-1", caption: "First", durationSec: 1 },
            { caption: "Second", durationSec: 1 },
          ],
        },
      ],
    };
    await expect(resolveStoryboardAudio(dupKeySb, { baseDir: workDir })).rejects.toBeInstanceOf(
      F10Error,
    );

    // Worker failure settles cleanly without unhandled rejection
    const failSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "f1", caption: "One." }),
            beat({ id: "f2", caption: "Two." }),
            beat({ id: "f3", caption: "Three." }),
          ],
        }),
      ],
    });
    let errCaught: unknown;
    try {
      await resolveStoryboardAudio(failSb, {
        baseDir: workDir,
        concurrency: 2,
        ttsOptions: {
          apiKey: "k",
          maxRetries: 0,
          fetch: () => Promise.resolve(new Response("boom", { status: 400 })),
        },
      });
    } catch (err: unknown) {
      errCaught = err;
    }
    expect(isVideoError(errCaught) && errCaught.code === "TTS_REQUEST_FAILED").toBe(true);
  });

  it("defaults cold TTS concurrency to 2 for Gemini (overridable) and 4 for other providers, completing >10-beat Gemini runs across 429 RetryInfo windows", async () => {
    const workDir = makeTempDir("f10-cache-gemini-conc-");
    const wavBytes = makePaddedSpeechWav(24_000, 0.25, 0.1);
    const geminiOkBody = JSON.stringify({
      candidates: [
        {
          content: {
            parts: [
              {
                inlineData: {
                  mimeType: "audio/wav",
                  data: Buffer.from(wavBytes).toString("base64"),
                },
              },
            ],
          },
        },
      ],
    });

    const sixBeats = Array.from({ length: 6 }, (_, i) =>
      beat({ id: `b${i}`, caption: `Beat number ${i}.` }),
    );

    // 1. Default Gemini concurrency === 2
    let inFlight = 0;
    let peakGeminiDefault = 0;
    const geminiDefaultFetch: FetchLike = async () => {
      inFlight += 1;
      if (inFlight > peakGeminiDefault) {
        peakGeminiDefault = inFlight;
      }
      await new Promise((r) => setTimeout(r, 15));
      inFlight -= 1;
      return new Response(geminiOkBody, {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    };

    await resolveStoryboardAudio(
      storyboard({
        voice: { provider: "gemini", voiceId: "Kore" },
        scenes: [scene({ pageId: "p1", beats: sixBeats })],
      }),
      {
        baseDir: workDir,
        cacheDir: join(workDir, "cache-gem-default"),
        ttsOptions: { fetch: geminiDefaultFetch, apiKey: "gem-key" },
      },
    );
    expect(peakGeminiDefault).toBe(2);

    // 2. Explicit concurrency override (4) is respected for Gemini
    inFlight = 0;
    let peakGeminiOverride = 0;
    const geminiOverrideFetch: FetchLike = async () => {
      inFlight += 1;
      if (inFlight > peakGeminiOverride) {
        peakGeminiOverride = inFlight;
      }
      await new Promise((r) => setTimeout(r, 15));
      inFlight -= 1;
      return new Response(geminiOkBody, {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    };

    await resolveStoryboardAudio(
      storyboard({
        voice: { provider: "gemini", voiceId: "Kore" },
        scenes: [scene({ pageId: "p1", beats: sixBeats })],
      }),
      {
        baseDir: workDir,
        cacheDir: join(workDir, "cache-gem-override"),
        concurrency: 4,
        ttsOptions: { fetch: geminiOverrideFetch, apiKey: "gem-key" },
      },
    );
    expect(peakGeminiOverride).toBe(4);

    // 3. Non-Gemini (openai) keeps default concurrency === 4
    inFlight = 0;
    let peakOpenAiDefault = 0;
    const openAiFetch: FetchLike = async () => {
      inFlight += 1;
      if (inFlight > peakOpenAiDefault) {
        peakOpenAiDefault = inFlight;
      }
      await new Promise((r) => setTimeout(r, 15));
      inFlight -= 1;
      return new Response(wavBytes, {
        status: 200,
        headers: { "content-type": "audio/wav" },
      });
    };

    await resolveStoryboardAudio(
      storyboard({
        voice: { provider: "openai", voiceId: "alloy" },
        scenes: [scene({ pageId: "p1", beats: sixBeats })],
      }),
      {
        baseDir: workDir,
        cacheDir: join(workDir, "cache-oai-default"),
        ttsOptions: { fetch: openAiFetch, apiKey: "oai-key" },
      },
    );
    expect(peakOpenAiDefault).toBe(4);

    // 4. Simulated Tier 1 10-req window on a 13-beat Gemini storyboard succeeds in one shot
    const thirteenBeats = Array.from({ length: 13 }, (_, i) =>
      beat({ id: `k${i}`, caption: `Keynote beat ${i}.` }),
    );
    let windowCount = 0;
    let windowResetAt = 0;
    let hit429Count = 0;
    const rateLimitedGeminiFetch: FetchLike = () => {
      const now = Date.now();
      if (windowResetAt > 0 && now >= windowResetAt) {
        windowCount = 0;
        windowResetAt = 0;
      }
      if (windowCount >= 10) {
        hit429Count += 1;
        if (windowResetAt === 0) {
          windowResetAt = now + 25;
        }
        const remainingSec = Math.max(0.01, (windowResetAt - now) / 1000);
        return Promise.resolve(
          new Response(
            JSON.stringify({
              error: {
                code: 429,
                message: "Quota exceeded for metric: generate_requests_per_model, limit: 10",
                status: "RESOURCE_EXHAUSTED",
                details: [
                  {
                    "@type": "type.googleapis.com/google.rpc.RetryInfo",
                    retryDelay: `${remainingSec.toFixed(3)}s`,
                  },
                ],
              },
            }),
            { status: 429, headers: { "content-type": "application/json" } },
          ),
        );
      }
      windowCount += 1;
      return Promise.resolve(
        new Response(geminiOkBody, {
          status: 200,
          headers: { "content-type": "application/json" },
        }),
      );
    };

    const fullRun = await resolveStoryboardAudio(
      storyboard({
        voice: { provider: "gemini", voiceId: "Kore" },
        scenes: [scene({ pageId: "p1", beats: thirteenBeats })],
      }),
      {
        baseDir: workDir,
        cacheDir: join(workDir, "cache-gem-13"),
        ttsOptions: { fetch: rateLimitedGeminiFetch, apiKey: "gem-key", retryBaseDelayMs: 1 },
      },
    );
    expect(hit429Count).toBeGreaterThanOrEqual(1);
    expect(fullRun.stats.synthesized).toBe(13);
    expect(fullRun.clips.size).toBe(13);
  });

  it("commits concurrent non-deterministic writes to the same cache hash without tearing or TTS_CACHE_CORRUPT", async () => {
    const workDir = makeTempDir("f10-cache-race-");
    const cacheDir = join(workDir, "shared-cache");

    for (let iter = 0; iter < 8; iter += 1) {
      const sb = storyboard({
        voice: { provider: "openai", voiceId: "alloy" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [beat({ id: "b1", caption: `Concurrent cache iteration ${iter}.` })],
          }),
        ],
      });

      const wavA = makePaddedSpeechWav(24_000, 0.25, 0);
      const wavB = makePaddedSpeechWav(24_000, 0.4, 0);

      let started = 0;
      let releaseBoth!: () => void;
      const barrier = new Promise<void>((resolveBarrier) => {
        releaseBoth = resolveBarrier;
      });

      const makeRacySynth = (wavBytes: Uint8Array, delayMs: number): TtsSynthesizer => ({
        async synthesize() {
          started += 1;
          if (started === 2) {
            releaseBoth();
          }
          await barrier;
          if (delayMs > 0) {
            await new Promise((r) => setTimeout(r, delayMs));
          }
          const durationSec = wavBytes === wavA ? 0.25 : 0.4;
          return {
            wavBytes,
            sampleRate: 24_000,
            channels: 1,
            frameCount: Math.round(24_000 * durationSec),
            durationSec,
          };
        },
      });

      const [resA, resB] = await Promise.all([
        resolveStoryboardAudio(sb, {
          baseDir: workDir,
          cacheDir,
          trim: false,
          synthesizer: makeRacySynth(wavA, 0),
        }),
        resolveStoryboardAudio(sb, {
          baseDir: workDir,
          cacheDir,
          trim: false,
          synthesizer: makeRacySynth(wavB, 0),
        }),
      ]);

      const clipA = resA.clips.get("b1");
      const clipB = resB.clips.get("b1");
      expect(clipA).toBeDefined();
      expect(clipB).toBeDefined();

      // Offline warm read must validate cleanly against disk without TTS_CACHE_CORRUPT,
      // and both concurrent callers must agree with the committed disk entry.
      const warm = await resolveStoryboardAudio(sb, {
        baseDir: workDir,
        cacheDir,
        trim: false,
        offline: true,
      });
      const warmClip = warm.clips.get("b1");
      expect(warmClip).toBeDefined();
      if (clipA === undefined || clipB === undefined || warmClip === undefined) {
        throw new Error("expected concurrent cache clips to be defined");
      }
      expect(clipA.durationSec).toBe(warmClip.durationSec);
      expect(clipB.durationSec).toBe(warmClip.durationSec);
      expect(Buffer.compare(Buffer.from(clipA.wavBytes), Buffer.from(warmClip.wavBytes))).toBe(0);
      expect(Buffer.compare(Buffer.from(clipB.wavBytes), Buffer.from(warmClip.wavBytes))).toBe(0);
    }

    const finalFiles = readdirSync(cacheDir);
    expect(finalFiles.length).toBe(8);
    expect(finalFiles.every((f) => f.endsWith(".wav"))).toBe(true);
  });

  it("aborts sibling in-flight TTS requests on first worker failure and honors pre-aborted signal on warm cache", async () => {
    const workDir = makeTempDir("f10-cache-abort-");
    const cacheDir = join(workDir, "cache");
    const sb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "fail-fast", caption: "First beat fails immediately." }),
            beat({ id: "slow-sibling", caption: "Second beat waits for cancellation." }),
          ],
        }),
      ],
    });

    let siblingAborted = false;
    let siblingStarted!: () => void;
    const siblingStartedPromise = new Promise<void>((r) => {
      siblingStarted = r;
    });

    const synth: TtsSynthesizer = {
      async synthesize(req, opts) {
        if (req.beatKey === "fail-fast") {
          await siblingStartedPromise;
          throw new VideoError("TTS_REQUEST_FAILED", "HTTP 401 unauthorized", {
            provider: "openai",
            beatKey: req.beatKey,
            status: 401,
          });
        }
        siblingStarted();
        return await new Promise((_resolve, reject) => {
          const onAbort = (): void => {
            siblingAborted = true;
            reject(new VideoError("TTS_REQUEST_FAILED", "aborted", { beatKey: req.beatKey }));
          };
          if (opts?.signal?.aborted === true) {
            onAbort();
            return;
          }
          opts?.signal?.addEventListener("abort", onAbort, { once: true });
        });
      },
    };

    await expect(
      resolveStoryboardAudio(sb, {
        baseDir: workDir,
        cacheDir,
        concurrency: 2,
        synthesizer: synth,
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
      beatKey: "fail-fast",
      status: 401,
    });
    expect(siblingAborted).toBe(true);

    // Pre-aborted signal on a warm cached storyboard must reject instead of succeeding.
    const singleSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "warm1", caption: "Warm clip." })] })],
    });
    const warmWav = makePaddedSpeechWav(24_000, 0.3, 0);
    await resolveStoryboardAudio(singleSb, {
      baseDir: workDir,
      cacheDir,
      synthesizer: {
        synthesize: () =>
          Promise.resolve({
            wavBytes: warmWav,
            sampleRate: 24_000,
            channels: 1,
            frameCount: 7_200,
            durationSec: 0.3,
          }),
      },
    });
    const preAborted = new AbortController();
    preAborted.abort(new Error("caller already cancelled"));
    await expect(
      resolveStoryboardAudio(singleSb, {
        baseDir: workDir,
        cacheDir,
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
    });
  });

  it("avoids reader/writer tearing across concurrent processes with zero lockfiles or sidecars", async () => {
    const workDir = makeTempDir("f10-cache-mp-");
    const raceCacheDir = join(workDir, "mp-race-cache");
    const writerScript = `
      import { resolveStoryboardAudio } from ${JSON.stringify(DIST_CACHE_URL)};
      import { encodeWavPcm16 } from ${JSON.stringify(DIST_WAV_URL)};
      import { storyboard, scene, beat } from ${JSON.stringify(DIST_VIDEO_URL)};
      const wav = encodeWavPcm16(new Float32Array(2400).fill(0.1), 24000, 1);
      const synth = {
        async synthesize() {
          return { wavBytes: wav, sampleRate: 24000, channels: 1, frameCount: 2400, durationSec: 0.1 };
        },
      };
      for (let i = 0; i < 40; i += 1) {
        const sb = storyboard({
          voice: { provider: "openai", voiceId: "alloy" },
          scenes: [scene({ pageId: "p1", beats: [beat({ id: "b1", caption: "MP race " + i })] })],
        });
        await resolveStoryboardAudio(sb, {
          baseDir: ${JSON.stringify(workDir)},
          cacheDir: ${JSON.stringify(raceCacheDir)},
          trim: false,
          synthesizer: synth,
        });
      }
    `;
    const readerScript = `
      import { resolveStoryboardAudio } from ${JSON.stringify(DIST_CACHE_URL)};
      import { storyboard, scene, beat } from ${JSON.stringify(DIST_VIDEO_URL)};
      let corrupt = 0;
      let firstMsg = "";
      for (let i = 0; i < 40; i += 1) {
        const sb = storyboard({
          voice: { provider: "openai", voiceId: "alloy" },
          scenes: [scene({ pageId: "p1", beats: [beat({ id: "b1", caption: "MP race " + i })] })],
        });
        const deadline = Date.now() + 500;
        while (Date.now() < deadline) {
          try {
            await resolveStoryboardAudio(sb, {
              baseDir: ${JSON.stringify(workDir)},
              cacheDir: ${JSON.stringify(raceCacheDir)},
              trim: false,
              offline: true,
            });
            break;
          } catch (err) {
            if (err?.code === "TTS_CACHE_CORRUPT") {
              corrupt += 1;
              if (!firstMsg) firstMsg = err.message;
              break;
            }
            if (err?.code !== "TTS_CACHE_MISS") throw err;
          }
        }
        if (corrupt > 0) break;
      }
      console.log(JSON.stringify({ corrupt, firstMsg }));
    `;
    const writer = spawn(process.execPath, ["--input-type=module", "-e", writerScript], {
      stdio: ["ignore", "pipe", "pipe"],
    });
    const reader = spawn(process.execPath, ["--input-type=module", "-e", readerScript], {
      stdio: ["ignore", "pipe", "pipe"],
    });
    let readerOut = "";
    let readerErr = "";
    let writerErr = "";
    reader.stdout.setEncoding("utf8");
    reader.stderr.setEncoding("utf8");
    writer.stderr.setEncoding("utf8");
    reader.stdout.on("data", (d: string) => {
      readerOut += d;
    });
    reader.stderr.on("data", (d: string) => {
      readerErr += d;
    });
    writer.stderr.on("data", (d: string) => {
      writerErr += d;
    });

    const [writerExit, readerExit] = await Promise.all([
      new Promise<number | null>((resolveExit) => writer.once("exit", (code) => resolveExit(code))),
      new Promise<number | null>((resolveExit) => reader.once("exit", (code) => resolveExit(code))),
    ]);
    expect(writerExit, writerErr).toBe(0);
    expect(readerExit, readerErr).toBe(0);
    expect(JSON.parse(readerOut.trim())).toEqual({ corrupt: 0, firstMsg: "" });
    const raceFiles = readdirSync(raceCacheDir);
    expect(raceFiles.length).toBe(40);
    expect(raceFiles.every((f) => f.endsWith(".wav"))).toBe(true);
  }, 20_000);

  it("honors abort across prerecorded, warm cache-hit, and cold synthesis stages without spurious progress", async () => {
    const workDir = makeTempDir("f10-cache-abort-stages-");
    const wavBytes = makePaddedSpeechWav(24_000, 0.2, 0);
    writeFileSync(join(workDir, "clip1.wav"), wavBytes);

    // 1. Abort triggered during prerecorded beat stops before Stage 4 cold synthesis
    const mixedColdSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "pre1", audioFile: "clip1.wav" }),
            beat({ id: "tts1", caption: "Should never start synthesizing after abort." }),
          ],
        }),
      ],
    });
    const abortColdCtrl = new AbortController();
    const coldEvents: TtsProgressEvent[] = [];
    let synthCalls = 0;
    await expect(
      resolveStoryboardAudio(mixedColdSb, {
        baseDir: workDir,
        cacheDir: join(workDir, "mixed-abort-cache"),
        signal: abortColdCtrl.signal,
        onProgress: (ev) => {
          coldEvents.push(ev);
          if (ev.status === "prerecorded") {
            abortColdCtrl.abort(new Error("abort right after prerecorded"));
          }
        },
        synthesizer: {
          synthesize() {
            synthCalls += 1;
            return Promise.reject(new Error("should not be called"));
          },
        },
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
    });
    expect(synthCalls).toBe(0);
    expect(coldEvents.some((e) => e.status === "synthesizing")).toBe(false);

    // Pre-warm a cache entry for all-warm / mixed-warm abort checks (coldGroups.length === 0)
    const warmCacheDir = join(workDir, "warm-abort-cache");
    const warmSeedSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "seed", caption: "Warm beat." })] })],
    });
    await resolveStoryboardAudio(warmSeedSb, {
      baseDir: workDir,
      cacheDir: warmCacheDir,
      trim: false,
      synthesizer: {
        synthesize: () =>
          Promise.resolve({
            wavBytes,
            sampleRate: 24_000,
            channels: 1,
            frameCount: 4_800,
            durationSec: 0.2,
          }),
      },
    });

    // 2. Abort on prerecorded followed by warm cache-hit (zero cold groups) rejects without emitting cache-hit
    const mixedWarmSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "pre1", audioFile: "clip1.wav" }),
            beat({ id: "w1", caption: "Warm beat." }),
          ],
        }),
      ],
    });
    const abortMixedWarm = new AbortController();
    const mixedWarmEvents: TtsProgressEvent[] = [];
    await expect(
      resolveStoryboardAudio(mixedWarmSb, {
        baseDir: workDir,
        cacheDir: warmCacheDir,
        trim: false,
        signal: abortMixedWarm.signal,
        onProgress: (ev) => {
          mixedWarmEvents.push(ev);
          if (ev.status === "prerecorded") {
            abortMixedWarm.abort(new Error("abort before warm cache-hit"));
          }
        },
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
    });
    expect(mixedWarmEvents.map((e) => e.status)).toEqual(["prerecorded"]);

    // 3. Abort on first warm cache-hit stops second warm cache-hit and rejects even with zero cold groups
    const twoWarmSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "w1", caption: "Warm beat." }),
            beat({ id: "w2", caption: "Warm beat." }),
          ],
        }),
      ],
    });
    const abortTwoWarm = new AbortController();
    const twoWarmEvents: TtsProgressEvent[] = [];
    await expect(
      resolveStoryboardAudio(twoWarmSb, {
        baseDir: workDir,
        cacheDir: warmCacheDir,
        trim: false,
        signal: abortTwoWarm.signal,
        onProgress: (ev) => {
          twoWarmEvents.push(ev);
          if (ev.beatKey === "w1") {
            abortTwoWarm.abort(new Error("abort on w1"));
          }
        },
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
    });
    expect(twoWarmEvents.map((e) => e.beatKey)).toEqual(["w1"]);

    // 4. Abort on the final warm beat's onProgress still rejects rather than returning success
    const abortFinalWarm = new AbortController();
    await expect(
      resolveStoryboardAudio(warmSeedSb, {
        baseDir: workDir,
        cacheDir: warmCacheDir,
        trim: false,
        signal: abortFinalWarm.signal,
        onProgress: () => {
          abortFinalWarm.abort(new Error("abort on final beat"));
        },
      }),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
    });

    // 5. Abort arriving while commitCacheEntryOnce is linking on disk must NOT emit a
    // post-abort "synthesized" (or follower "cache-hit") progress event before rejecting.
    const commitAbortSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "c1", caption: "Mid-commit abort beat." }),
            beat({ id: "c1-dup", caption: "Mid-commit abort beat." }),
          ],
        }),
      ],
    });
    const abortDuringCommit = new AbortController();
    const commitAbortEvents: TtsProgressEvent[] = [];
    fsHooks.beforeLink = () => {
      abortDuringCommit.abort(new Error("abort during link"));
    };
    try {
      await expect(
        resolveStoryboardAudio(commitAbortSb, {
          baseDir: workDir,
          cacheDir: join(workDir, "commit-abort-cache"),
          trim: false,
          signal: abortDuringCommit.signal,
          onProgress: (ev) => {
            commitAbortEvents.push(ev);
          },
          synthesizer: {
            synthesize: () =>
              Promise.resolve({
                wavBytes,
                sampleRate: 24_000,
                channels: 1,
                frameCount: 4_800,
                durationSec: 0.2,
              }),
          },
        }),
      ).rejects.toMatchObject({
        name: "VideoError",
        code: "TTS_REQUEST_FAILED",
      });
    } finally {
      fsHooks.beforeLink = undefined;
    }
    expect(commitAbortEvents.map((e) => e.status)).toEqual(["synthesizing"]);
  });
});
