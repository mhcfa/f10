import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it } from "vitest";

import { F10Error } from "../../src/errors.js";
import {
  DEFAULT_TTS_CACHE_SUBDIR,
  computeTtsCacheKey,
  resolveStoryboardAudio,
} from "../../src/node/video/cache.js";
import type { TtsProgressEvent } from "../../src/node/video/cache.js";
import { isVideoError } from "../../src/node/video/errors.js";
import { DEFAULT_OPENAI_BASE_URL, DEFAULT_OPENAI_TTS_MODEL } from "../../src/node/video/tts.js";
import type { FetchLike } from "../../src/node/video/tts.js";
import { encodeWavPcm16 } from "../../src/node/video/wav.js";
import { beat, scene, storyboard } from "../../src/video/builders.js";
import { DEFAULT_GEMINI_TTS_MODEL } from "../../src/video/spec.js";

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

    // Verify no leftover temp files and zero API key leaks in sidecars
    const cacheFiles = readdirSync(cold.cacheDir);
    expect(cacheFiles.some((f) => f.includes(".tmp-"))).toBe(false);
    for (const file of cacheFiles.filter((f) => f.endsWith(".json"))) {
      const content = readFileSync(join(cold.cacheDir, file), "utf8");
      expect(content).not.toContain(secretKey);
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

  it("throws TTS_CACHE_CORRUPT on orphaned files, invalid sidecar JSON, or WAV/sidecar metadata mismatch", async () => {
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

    const jsonPath = join(first.cacheDir, `${hash}.json`);
    const wavPath = join(first.cacheDir, `${hash}.wav`);
    const origJson = readFileSync(jsonPath, "utf8");

    // 1. Corrupt JSON
    writeFileSync(jsonPath, "{not-json", "utf8");
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 2. Metadata frameCount mismatch against WAV
    const parsed: unknown = JSON.parse(origJson);
    if (typeof parsed === "object" && parsed !== null) {
      writeFileSync(jsonPath, JSON.stringify({ ...parsed, frameCount: 999_999 }), "utf8");
    }
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 3. Orphaned WAV (missing .json)
    unlinkSync(jsonPath);
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 4. Orphaned JSON (missing .wav)
    writeFileSync(jsonPath, origJson, "utf8");
    unlinkSync(wavPath);
    await expect(resolveStoryboardAudio(sb, { baseDir: workDir })).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_CACHE_CORRUPT",
      cacheHash: hash,
    });

    // 5. Corrupt WAV file also triggers TTS_CACHE_CORRUPT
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

    const dupKeySb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({ id: "scene-0.beat-1", caption: "First", durationSec: 1 }),
            beat({ caption: "Second", durationSec: 1 }),
          ],
        }),
      ],
    });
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
});
