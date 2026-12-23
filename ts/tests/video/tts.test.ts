import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it, vi } from "vitest";

import { F10Error } from "../../src/errors.js";
import { isVideoError } from "../../src/node/video/errors.js";
import {
  DEFAULT_ELEVENLABS_TTS_MODEL,
  DEFAULT_OPENAI_TTS_MODEL,
  createDefaultTtsSynthesizer,
  synthesizeBeat,
} from "../../src/node/video/tts.js";
import type { FetchLike } from "../../src/node/video/tts.js";
import { createSilenceWavPcm16, encodeWavPcm16, parseWavHeader } from "../../src/node/video/wav.js";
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

function makeToneWav(sampleRate: number, frames: number, channels: 1 | 2 = 1): Uint8Array {
  const samples = new Float32Array(frames * channels);
  for (let i = 0; i < frames; i += 1) {
    const v = Math.sin((2 * Math.PI * 440 * i) / sampleRate) * 0.25;
    for (let c = 0; c < channels; c += 1) {
      samples[i * channels + c] = v;
    }
  }
  return encodeWavPcm16(samples, sampleRate, channels);
}

function makeStreamingSentinelWav(sampleRate: number, frames: number): Uint8Array {
  const canonical = makeToneWav(sampleRate, frames, 1);
  const copy = new Uint8Array(canonical);
  const view = new DataView(copy.buffer);
  view.setUint32(4, 0xffff_ffff, true); // RIFF streaming sentinel
  view.setUint32(40, 0xffff_ffff, true); // data streaming sentinel
  return copy;
}

function parseRequestBodyJson(init?: RequestInit): unknown {
  return JSON.parse(typeof init?.body === "string" ? init.body : "");
}

const badBase64Fetch: FetchLike = () =>
  Promise.resolve(
    new Response(
      JSON.stringify({
        candidates: [
          { content: { parts: [{ inlineData: { mimeType: "audio/wav", data: "!!!bad!!!" } }] } },
        ],
      }),
      { status: 200 },
    ),
  );

const zeroFrameFetch: FetchLike = () =>
  Promise.resolve(
    new Response(
      JSON.stringify({
        candidates: [
          {
            content: {
              parts: [
                {
                  inlineData: {
                    mimeType: "audio/wav",
                    data: Buffer.from(createSilenceWavPcm16(0, 24_000, 1)).toString("base64"),
                  },
                },
              ],
            },
          },
        ],
      }),
      { status: 200 },
    ),
  );

const jsonFetch: FetchLike = () =>
  Promise.resolve(
    new Response('{"error":"oops"}', {
      status: 200,
      headers: { "content-type": "application/json" },
    }),
  );

const oddFetch: FetchLike = () =>
  Promise.resolve(
    new Response(new Uint8Array([1, 2, 3]), {
      status: 200,
      headers: { "content-type": "application/octet-stream" },
    }),
  );

function makeGemini429(retryDelay: string): Response {
  return new Response(
    JSON.stringify({
      error: {
        code: 429,
        message: "Quota exceeded for metric: generate_requests_per_model, limit: 10",
        status: "RESOURCE_EXHAUSTED",
        details: [
          {
            "@type": "type.googleapis.com/google.rpc.QuotaFailure",
            violations: [{ quotaId: "GenerateRequestsPerMinutePerProjectPerModel" }],
          },
          {
            "@type": "type.googleapis.com/google.rpc.RetryInfo",
            retryDelay,
          },
        ],
      },
    }),
    { status: 429, headers: { "content-type": "application/json" } },
  );
}

describe("Scenario 3: Zero-dep fetch TTS provider adapters (Gemini, ElevenLabs, OpenAI/local HTTP, prerecorded)", () => {
  it("synthesizes Gemini 3.8 audio/wav and Gemini 3.1 audio/L16;codec=pcm;rate=24000 without systemInstruction or speed", async () => {
    const wavPayload = makeToneWav(24_000, 2_400, 1);
    let capturedUrl = "";
    let capturedHeaders: Record<string, string> = {};
    let capturedBody: unknown = undefined;

    const mockFetch: FetchLike = (input, init) => {
      capturedUrl = String(input);
      capturedHeaders = Object.fromEntries(new Headers(init?.headers).entries());
      capturedBody = parseRequestBodyJson(init);
      return Promise.resolve(
        new Response(
          JSON.stringify({
            candidates: [
              {
                content: {
                  parts: [
                    {
                      inlineData: {
                        mimeType: "audio/wav",
                        data: Buffer.from(wavPayload).toString("base64"),
                      },
                    },
                  ],
                },
              },
            ],
          }),
          { status: 200, headers: { "content-type": "application/json" } },
        ),
      );
    };

    const res38 = await synthesizeBeat(
      {
        text: "Revenue expanded twelve percent.",
        beatKey: "intro",
        voice: {
          provider: "gemini",
          voiceId: "Kore",
          speed: 1.15,
          style: "Calm executive briefing",
          languageCode: "en-US",
        },
      },
      { fetch: mockFetch, env: { GEMINI_API_KEY: "gem-test-key" } },
    );

    expect(capturedUrl).toBe(
      `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(DEFAULT_GEMINI_TTS_MODEL)}:generateContent`,
    );
    expect(capturedHeaders["x-goog-api-key"]).toBe("gem-test-key");
    expect(
      typeof capturedBody === "object" &&
        capturedBody !== null &&
        Object.hasOwn(capturedBody, "systemInstruction"),
    ).toBe(false);
    expect(JSON.stringify(capturedBody)).not.toContain('"speed"');
    expect(capturedBody).toEqual({
      contents: [
        {
          parts: [
            {
              text: "Revenue expanded twelve percent.",
              speechMetadata: { style: "Calm executive briefing" },
            },
          ],
        },
      ],
      generationConfig: {
        responseModalities: ["AUDIO"],
        speechConfig: {
          voiceConfig: {
            voice: "Kore",
          },
          languageCode: "en-US",
        },
      },
    });
    expect(res38.sampleRate).toBe(24_000);
    expect(res38.channels).toBe(1);
    expect(res38.frameCount).toBe(2_400);
    expect(parseWavHeader(res38.wavBytes).durationSec).toBeCloseTo(0.1, 6);

    // Gemini 3.8 custom stored voice ID (`voice_...`) with calibrated style
    await synthesizeBeat(
      {
        text: "Quarterly revenue reached new highs.",
        beatKey: "custom-voice",
        voice: {
          provider: "gemini",
          voiceId: "voice_abc123xyz",
          style: "Natural, conversational delivery with relaxed pace.",
        },
      },
      { fetch: mockFetch, apiKey: "gem-test-key" },
    );
    expect(capturedBody).toEqual({
      contents: [
        {
          parts: [
            {
              text: "Quarterly revenue reached new highs.",
              speechMetadata: { style: "Natural, conversational delivery with relaxed pace." },
            },
          ],
        },
      ],
      generationConfig: {
        responseModalities: ["AUDIO"],
        speechConfig: {
          voiceConfig: {
            voice: "voice_abc123xyz",
          },
        },
      },
    });

    // Gemini 3.1 raw headerless PCM16 (`audio/L16;codec=pcm;rate=24000`)
    const rawPcm = wavPayload.subarray(44);
    let capturedBody31: unknown = undefined;
    const mockFetch31: FetchLike = (_input, init) => {
      capturedBody31 = parseRequestBodyJson(init);
      return Promise.resolve(
        new Response(
          JSON.stringify({
            candidates: [
              {
                content: {
                  parts: [
                    {
                      inlineData: {
                        mimeType: "audio/L16;codec=pcm;rate=24000",
                        data: Buffer.from(rawPcm).toString("base64"),
                      },
                    },
                  ],
                },
              },
            ],
          }),
          { status: 200, headers: { "content-type": "application/json" } },
        ),
      );
    };

    const res31 = await synthesizeBeat(
      {
        text: "Hello preview.",
        voice: {
          provider: "gemini",
          model: "gemini-3.1-flash-tts-preview",
          voiceId: "Puck",
        },
      },
      { fetch: mockFetch31, apiKey: "gem-preview-key" },
    );
    expect(capturedBody31).toEqual({
      contents: [{ parts: [{ text: "Hello preview." }] }],
      generationConfig: {
        responseModalities: ["AUDIO"],
        speechConfig: {
          voiceConfig: {
            voice: "Puck",
          },
        },
      },
    });
    expect(res31.sampleRate).toBe(24_000);
    expect(res31.channels).toBe(1);
    expect(res31.frameCount).toBe(2_400);
    expect(res31.wavBytes.byteLength).toBe(44 + rawPcm.byteLength);

    // Rejects invalid base64 & 0-frame audio with TTS_INVALID_RESPONSE
    await expect(
      synthesizeBeat(
        { text: "bad", voice: { provider: "gemini", voiceId: "Kore" } },
        { fetch: badBase64Fetch, apiKey: "k" },
      ),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_INVALID_RESPONSE",
      provider: "gemini",
    });

    await expect(
      synthesizeBeat(
        { text: "empty", voice: { provider: "gemini", voiceId: "Kore" } },
        { fetch: zeroFrameFetch, apiKey: "k" },
      ),
    ).rejects.toMatchObject({ name: "VideoError", code: "TTS_INVALID_RESPONSE" });
  });

  it("synthesizes ElevenLabs pcm_24000 with optional speed and continuity context, rejecting text/json 200 bodies", async () => {
    const rawPcm = makeToneWav(24_000, 1_200, 1).subarray(44);
    let capturedUrl = "";
    let capturedHeaders: Record<string, string> = {};
    let capturedBody: unknown = undefined;

    const mockFetch: FetchLike = (input, init) => {
      capturedUrl = String(input);
      capturedHeaders = Object.fromEntries(new Headers(init?.headers).entries());
      capturedBody = parseRequestBodyJson(init);
      return Promise.resolve(
        new Response(rawPcm, { status: 200, headers: { "content-type": "audio/pcm" } }),
      );
    };

    const res = await synthesizeBeat(
      {
        text: "Second sentence.",
        previousText: "First sentence.",
        nextText: "Third sentence.",
        voice: {
          provider: "elevenlabs",
          voiceId: "voice/abc",
          speed: 1.05,
          continuity: true,
        },
      },
      { fetch: mockFetch, env: { ELEVENLABS_API_KEY: "el-key" } },
    );

    expect(capturedUrl).toBe(
      "https://api.elevenlabs.io/v1/text-to-speech/voice%2Fabc?output_format=pcm_24000",
    );
    expect(capturedHeaders["xi-api-key"]).toBe("el-key");
    expect(capturedBody).toEqual({
      text: "Second sentence.",
      model_id: DEFAULT_ELEVENLABS_TTS_MODEL,
      voice_settings: { speed: 1.05 },
      previous_text: "First sentence.",
      next_text: "Third sentence.",
    });
    expect(res.sampleRate).toBe(24_000);
    expect(res.channels).toBe(1);
    expect(res.frameCount).toBe(1_200);

    // Rejects JSON 200 response
    await expect(
      synthesizeBeat(
        { text: "hi", voice: { provider: "elevenlabs", voiceId: "v1" } },
        { fetch: jsonFetch, apiKey: "el-key" },
      ),
    ).rejects.toMatchObject({ name: "VideoError", code: "TTS_INVALID_RESPONSE" });

    // Rejects odd-byte PCM response
    await expect(
      synthesizeBeat(
        { text: "hi", voice: { provider: "elevenlabs", voiceId: "v1" } },
        { fetch: oddFetch, apiKey: "el-key" },
      ),
    ).rejects.toMatchObject({ name: "VideoError", code: "TTS_INVALID_RESPONSE" });
  });

  it("synthesizes OpenAI cloud (requiring key) and keyless local loopback HTTP without leaking OPENAI_API_KEY, canonicalizing streaming WAV headers", async () => {
    const streamingWav = makeStreamingSentinelWav(24_000, 1_800);

    // Cloud api.openai.com requires OPENAI_API_KEY
    let fetchCalled = false;
    await expect(
      synthesizeBeat(
        { text: "Need auth", voice: { provider: "openai", voiceId: "alloy" } },
        {
          env: {},
          fetch: () => {
            fetchCalled = true;
            return Promise.resolve(new Response(streamingWav, { status: 200 }));
          },
        },
      ),
    ).rejects.toMatchObject({ name: "VideoError", code: "TTS_AUTH_MISSING", provider: "openai" });
    expect(fetchCalled).toBe(false);

    // Loopback http://127.0.0.1:8880/v1 succeeds WITHOUT forwarding env.OPENAI_API_KEY
    let localAuthHeader: string | undefined;
    let localUrl = "";
    let localBody: unknown = undefined;
    const localFetch: FetchLike = (input, init) => {
      localUrl = String(input);
      localAuthHeader = new Headers(init?.headers).get("authorization") ?? undefined;
      localBody = parseRequestBodyJson(init);
      return Promise.resolve(
        new Response(streamingWav, { status: 200, headers: { "content-type": "audio/wav" } }),
      );
    };

    const localRes = await synthesizeBeat(
      {
        text: "Local Kokoro speech.",
        voice: {
          provider: "openai",
          voiceId: "af_heart",
          baseUrl: "http://127.0.0.1:8880/v1/",
          speed: 1.1,
          instructions: "Clear broadcast delivery",
        },
      },
      { fetch: localFetch, env: { OPENAI_API_KEY: "sk-must-not-leak" } },
    );

    expect(localUrl).toBe("http://127.0.0.1:8880/v1/audio/speech");
    expect(localAuthHeader).toBeUndefined();
    expect(localBody).toEqual({
      model: DEFAULT_OPENAI_TTS_MODEL,
      voice: "af_heart",
      input: "Local Kokoro speech.",
      response_format: "wav",
      speed: 1.1,
      instructions: "Clear broadcast delivery",
    });
    expect(localRes.frameCount).toBe(1_800);
    // Output WAV must be strict canonical 44-byte PCM16 (streaming sentinels replaced!)
    const strictHeader = parseWavHeader(localRes.wavBytes, { allowStreamingSentinel: false });
    expect(strictHeader.frameCount).toBe(1_800);

    // Invalid baseUrl protocol rejects with F10Error("INVALID_VALUE")
    await expect(
      synthesizeBeat(
        {
          text: "Bad url",
          voice: { provider: "openai", voiceId: "alloy", baseUrl: "file:///etc/passwd" },
        },
        { fetch: localFetch, env: {} },
      ),
    ).rejects.toBeInstanceOf(F10Error);
  });

  it("loads prerecorded WAVs via beat.audioFile and voice.baseDir, blocks traversal, and throws AUDIO_FILE_NOT_FOUND", async () => {
    const dir = makeTempDir("f10-tts-prerec-");
    const wavA = makeToneWav(44_100, 4_410, 2);
    const wavB = makeToneWav(24_000, 1_200, 1);
    writeFileSync(join(dir, "intro.wav"), wavA);
    writeFileSync(join(dir, "custom.wav"), wavB);
    writeFileSync(join(dir, "..foo.wav"), wavB);

    // Provider prerecorded -> ${beatKey}.wav
    const resA = await synthesizeBeat(
      { text: "Ignored text", beatKey: "intro", voice: { provider: "prerecorded" } },
      { baseDir: dir },
    );
    expect(resA.sampleRate).toBe(44_100);
    expect(resA.channels).toBe(2);
    expect(resA.frameCount).toBe(4_410);

    // Valid `..`-prefixed filename inside audioRoot is permitted
    const resDotDot = await synthesizeBeat(
      { text: "", beatKey: "..foo", voice: { provider: "prerecorded" } },
      { baseDir: dir },
    );
    expect(resDotDot.sampleRate).toBe(24_000);
    expect(resDotDot.frameCount).toBe(1_200);

    // Explicit beat.audioFile overrides non-prerecorded voice (zero fetch calls)
    const synth = createDefaultTtsSynthesizer({
      baseDir: dir,
      fetch: () => Promise.reject(new Error("fetch must not be called")),
    });
    const resB = await synth.synthesize({
      text: "",
      audioFile: "custom.wav",
      voice: { provider: "gemini", voiceId: "Kore" },
    });
    expect(resB.sampleRate).toBe(24_000);
    expect(resB.frameCount).toBe(1_200);

    // Missing file -> VideoError("AUDIO_FILE_NOT_FOUND")
    await expect(
      synthesizeBeat(
        { text: "", beatKey: "missing", voice: { provider: "prerecorded" } },
        { baseDir: dir },
      ),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "AUDIO_FILE_NOT_FOUND",
      provider: "prerecorded",
      beatKey: "missing",
    });

    // Traversal in beatKey -> F10Error("INVALID_VALUE")
    for (const badKey of ["../escape", "sub/beat", "a\\b", "..", "."]) {
      await expect(
        synthesizeBeat(
          { text: "", beatKey: badKey, voice: { provider: "prerecorded" } },
          { baseDir: dir },
        ),
      ).rejects.toBeInstanceOf(F10Error);
    }
  });

  it("accepts Node's process.env directly and rejects control characters in VoiceSpec via normalizeVoiceSpec", async () => {
    const wavPayload = makeToneWav(24_000, 1_200, 1);
    const mockFetch: FetchLike = () =>
      Promise.resolve(
        new Response(wavPayload, { status: 200, headers: { "content-type": "audio/wav" } }),
      );

    // Node's process.env exotic object must be accepted by validateTtsOptions / isEnvRecord
    const envRes = await synthesizeBeat(
      {
        text: "Direct process.env test.",
        voice: {
          provider: "openai",
          voiceId: "alloy",
          baseUrl: "http://127.0.0.1:8880/v1",
        },
      },
      { fetch: mockFetch, env: process.env },
    );
    expect(envRes.frameCount).toBe(1_200);

    // Control character in VoiceSpec.voiceId must fail with F10Error("INVALID_VALUE")
    await expect(
      synthesizeBeat(
        {
          text: "Hello.",
          voice: { provider: "gemini", voiceId: "Kore\x00bad" },
        },
        { fetch: mockFetch, apiKey: "gem-test-key" },
      ),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
  });
});

describe("Scenario 4: TTS timeout, transient retry, and secret redaction", () => {
  it("retries transient HTTP 429 and 503 responses up to maxRetries and succeeds on 200", async () => {
    const wavPayload = makeToneWav(24_000, 1_200, 1);
    let attempts = 0;
    const flakyFetch: FetchLike = () => {
      attempts += 1;
      if (attempts === 1) {
        return Promise.resolve(
          new Response('{"error":{"message":"rate limited"}}', {
            status: 429,
            headers: { "retry-after": "0" },
          }),
        );
      }
      if (attempts === 2) {
        return Promise.resolve(new Response("service unavailable", { status: 503 }));
      }
      return Promise.resolve(
        new Response(wavPayload, { status: 200, headers: { "content-type": "audio/wav" } }),
      );
    };

    const res = await synthesizeBeat(
      { text: "Retry test", voice: { provider: "openai", voiceId: "alloy" } },
      {
        fetch: flakyFetch,
        apiKey: "sk-retry-test",
        maxRetries: 2,
        retryBaseDelayMs: 1,
      },
    );
    expect(attempts).toBe(3);
    expect(res.frameCount).toBe(1_200);
  });

  it("scrubs raw and URL-encoded API keys on terminal HTTP 401 failures without retrying", async () => {
    const secret = "sk-super/secret+key=123";
    const encodedSecret = encodeURIComponent(secret);
    let attempts = 0;
    const authFailFetch: FetchLike = () => {
      attempts += 1;
      return Promise.resolve(
        new Response(
          JSON.stringify({
            error: {
              message: `Invalid API key ${secret} (url form ${encodedSecret})`,
            },
          }),
          { status: 401, headers: { "content-type": "application/json" } },
        ),
      );
    };

    let caught: unknown;
    try {
      await synthesizeBeat(
        { text: "Secret check", beatKey: "b0", voice: { provider: "openai", voiceId: "alloy" } },
        { fetch: authFailFetch, apiKey: secret, maxRetries: 2, retryBaseDelayMs: 1 },
      );
    } catch (err: unknown) {
      caught = err;
    }

    expect(attempts).toBe(1);
    expect(isVideoError(caught)).toBe(true);
    if (isVideoError(caught)) {
      expect(caught.code).toBe("TTS_REQUEST_FAILED");
      expect(caught.status).toBe(401);
      expect(caught.provider).toBe("openai");
      expect(caught.beatKey).toBe("b0");
      expect(caught.message).not.toContain(secret);
      expect(caught.message).not.toContain(encodedSecret);
      expect(caught.message).toContain("[REDACTED]");
    }
  });

  it("redacts raw and URL-encoded API keys straddling the 512-char error snippet truncation boundary", async () => {
    const secret = "sk-straddle/secret+token=9876543210";
    const encodedSecret = encodeURIComponent(secret);

    for (const leakedForm of [secret, encodedSecret]) {
      const padding = "x".repeat(500);
      const bodyWithStraddle = `${padding}${leakedForm} trailing context after boundary`;
      const straddleFetch: FetchLike = () =>
        Promise.resolve(
          new Response(bodyWithStraddle, {
            status: 401,
            headers: { "content-type": "text/plain" },
          }),
        );

      let caught: unknown;
      try {
        await synthesizeBeat(
          { text: "Straddle", beatKey: "b1", voice: { provider: "openai", voiceId: "alloy" } },
          { fetch: straddleFetch, apiKey: secret, maxRetries: 0 },
        );
      } catch (err: unknown) {
        caught = err;
      }

      expect(isVideoError(caught)).toBe(true);
      if (isVideoError(caught)) {
        expect(caught.code).toBe("TTS_REQUEST_FAILED");
        expect(caught.status).toBe(401);
        expect(caught.message).not.toContain(secret);
        expect(caught.message).not.toContain(encodedSecret);
        expect(caught.message).not.toContain("sk-straddle");
        expect(caught.message).toContain("[REDACTED]");
      }
    }
  });

  it("throws TTS_TIMEOUT without retrying when request exceeds timeoutMs", async () => {
    let attempts = 0;
    const stalledFetch: FetchLike = (_input, init) => {
      attempts += 1;
      return new Promise<Response>((_resolve, reject) => {
        init?.signal?.addEventListener(
          "abort",
          () => {
            reject(init.signal?.reason ?? new DOMException("Timed out", "TimeoutError"));
          },
          { once: true },
        );
      });
    };

    await expect(
      synthesizeBeat(
        { text: "Slow call", beatKey: "slow", voice: { provider: "openai", voiceId: "alloy" } },
        { fetch: stalledFetch, apiKey: "sk-timeout", timeoutMs: 25, maxRetries: 2 },
      ),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_TIMEOUT",
      provider: "openai",
      beatKey: "slow",
    });
    expect(attempts).toBe(1);
  });

  it("honors Gemini JSON google.rpc.RetryInfo retryDelay with whole-second ceiling pad and fractional precision", async () => {
    const wavPayload = makeToneWav(24_000, 1_200, 1);
    const makeGeminiOk = (): Response =>
      new Response(
        JSON.stringify({
          candidates: [
            {
              content: {
                parts: [
                  {
                    inlineData: {
                      mimeType: "audio/wav",
                      data: Buffer.from(wavPayload).toString("base64"),
                    },
                  },
                ],
              },
            },
          ],
        }),
        { status: 200, headers: { "content-type": "application/json" } },
      );

    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      // 1. Whole-second "23s" pads +1s to 24_000ms (compensating for Google's whole-second floor)
      let attempts = 0;
      const wholeSecFetch: FetchLike = () => {
        attempts += 1;
        return Promise.resolve(attempts === 1 ? makeGemini429("23s") : makeGeminiOk());
      };
      const wholeSecPromise = synthesizeBeat(
        {
          text: "Retry whole seconds",
          beatKey: "g-23s",
          voice: { provider: "gemini", voiceId: "Kore" },
        },
        { fetch: wholeSecFetch, apiKey: "gem-key", retryBaseDelayMs: 1 },
      );
      await vi.advanceTimersByTimeAsync(23_999);
      expect(attempts).toBe(1);
      await vi.advanceTimersByTimeAsync(1);
      const wholeSecRes = await wholeSecPromise;
      expect(attempts).toBe(2);
      expect(wholeSecRes.frameCount).toBe(1_200);

      // 2. Whole-second "0s" pads +1s to 1_000ms so <1s remaining windows don't burn retries at 0ms
      attempts = 0;
      const zeroSecFetch: FetchLike = () => {
        attempts += 1;
        return Promise.resolve(attempts === 1 ? makeGemini429("0s") : makeGeminiOk());
      };
      const zeroSecPromise = synthesizeBeat(
        {
          text: "Retry zero seconds",
          beatKey: "g-0s",
          voice: { provider: "gemini", voiceId: "Kore" },
        },
        { fetch: zeroSecFetch, apiKey: "gem-key", retryBaseDelayMs: 1 },
      );
      await vi.advanceTimersByTimeAsync(999);
      expect(attempts).toBe(1);
      await vi.advanceTimersByTimeAsync(1);
      const zeroSecRes = await zeroSecPromise;
      expect(attempts).toBe(2);
      expect(zeroSecRes.frameCount).toBe(1_200);

      // 3. Explicit fractional duration "0.25s" waits exact ceil(250ms) without extra 1s pad
      attempts = 0;
      const fracFetch: FetchLike = () => {
        attempts += 1;
        return Promise.resolve(attempts === 1 ? makeGemini429("0.25s") : makeGeminiOk());
      };
      const fracPromise = synthesizeBeat(
        {
          text: "Retry fractional",
          beatKey: "g-frac",
          voice: { provider: "gemini", voiceId: "Kore" },
        },
        { fetch: fracFetch, apiKey: "gem-key", retryBaseDelayMs: 1 },
      );
      await vi.advanceTimersByTimeAsync(249);
      expect(attempts).toBe(1);
      await vi.advanceTimersByTimeAsync(1);
      const fracRes = await fracPromise;
      expect(attempts).toBe(2);
      expect(fracRes.frameCount).toBe(1_200);

      // 4. HTTP Retry-After header takes precedence over Gemini RetryInfo body
      attempts = 0;
      const headerWinsFetch: FetchLike = () => {
        attempts += 1;
        if (attempts === 1) {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                error: {
                  code: 429,
                  message: "Rate limited",
                  details: [
                    { "@type": "type.googleapis.com/google.rpc.RetryInfo", retryDelay: "30s" },
                  ],
                },
              }),
              {
                status: 429,
                headers: { "content-type": "application/json", "retry-after": "2" },
              },
            ),
          );
        }
        return Promise.resolve(makeGeminiOk());
      };
      const headerWinsPromise = synthesizeBeat(
        { text: "Header precedence", voice: { provider: "gemini", voiceId: "Kore" } },
        { fetch: headerWinsFetch, apiKey: "gem-key", retryBaseDelayMs: 1 },
      );
      await vi.advanceTimersByTimeAsync(1_999);
      expect(attempts).toBe(1);
      await vi.advanceTimersByTimeAsync(1);
      await headerWinsPromise;
      expect(attempts).toBe(2);

      // 5. Malformed RetryInfo falls back cleanly to exponential backoff
      attempts = 0;
      const malformedInfoFetch: FetchLike = () => {
        attempts += 1;
        return Promise.resolve(attempts === 1 ? makeGemini429("not-a-duration") : makeGeminiOk());
      };
      const malformedPromise = synthesizeBeat(
        { text: "Malformed RetryInfo", voice: { provider: "gemini", voiceId: "Kore" } },
        { fetch: malformedInfoFetch, apiKey: "gem-key", retryBaseDelayMs: 50 },
      );
      await vi.advanceTimersByTimeAsync(49);
      expect(attempts).toBe(1);
      await vi.advanceTimersByTimeAsync(1);
      await malformedPromise;
      expect(attempts).toBe(2);

      // 6. Caller abort cancels immediately during Gemini RetryInfo sleep
      const abortController = new AbortController();
      let abortAttempts = 0;
      const abortFetch: FetchLike = () => {
        abortAttempts += 1;
        return Promise.resolve(makeGemini429("23s"));
      };
      const abortPromise = synthesizeBeat(
        {
          text: "Abort during wait",
          beatKey: "g-abort",
          voice: { provider: "gemini", voiceId: "Kore" },
        },
        { fetch: abortFetch, apiKey: "gem-key", signal: abortController.signal },
      );
      await vi.advanceTimersByTimeAsync(50);
      expect(abortAttempts).toBe(1);
      abortController.abort(new Error("user cancelled"));
      await expect(abortPromise).rejects.toMatchObject({
        name: "VideoError",
        code: "TTS_REQUEST_FAILED",
        provider: "gemini",
        beatKey: "g-abort",
      });
      expect(abortAttempts).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("fails fast without sleeping when server retryDelay or Retry-After exceeds timeoutMs", async () => {
    let geminiAttempts = 0;
    const dailyQuotaFetch: FetchLike = () => {
      geminiAttempts += 1;
      return Promise.resolve(
        new Response(
          JSON.stringify({
            error: {
              code: 429,
              message: "Daily quota exhausted",
              details: [
                { "@type": "type.googleapis.com/google.rpc.RetryInfo", retryDelay: "36000s" },
              ],
            },
          }),
          { status: 429, headers: { "content-type": "application/json" } },
        ),
      );
    };

    await expect(
      synthesizeBeat(
        { text: "Daily limit", beatKey: "g-rpd", voice: { provider: "gemini", voiceId: "Kore" } },
        { fetch: dailyQuotaFetch, apiKey: "gem-key", timeoutMs: 5_000, maxRetries: 2 },
      ),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
      provider: "gemini",
      beatKey: "g-rpd",
      status: 429,
    });
    expect(geminiAttempts).toBe(1);

    let headerAttempts = 0;
    const hugeHeaderFetch: FetchLike = () => {
      headerAttempts += 1;
      return Promise.resolve(
        new Response('{"error":{"message":"Retry next hour"}}', {
          status: 429,
          headers: { "content-type": "application/json", "retry-after": "3600" },
        }),
      );
    };

    await expect(
      synthesizeBeat(
        {
          text: "Header limit",
          beatKey: "oai-rpd",
          voice: { provider: "openai", voiceId: "alloy" },
        },
        { fetch: hugeHeaderFetch, apiKey: "sk-key", timeoutMs: 5_000, maxRetries: 2 },
      ),
    ).rejects.toMatchObject({
      name: "VideoError",
      code: "TTS_REQUEST_FAILED",
      provider: "openai",
      beatKey: "oai-rpd",
      status: 429,
    });
    expect(headerAttempts).toBe(1);
  });

  it("rejects baseUrl with embedded credentials upfront without leaking secrets or retrying", async () => {
    let fetchCalls = 0;
    const spyFetch: FetchLike = () => {
      fetchCalls += 1;
      return Promise.resolve(new Response("unexpected", { status: 500 }));
    };

    let caught: unknown;
    try {
      await synthesizeBeat(
        {
          text: "Credential test",
          beatKey: "cred-url",
          voice: {
            provider: "openai",
            voiceId: "alloy",
            baseUrl: "https://alice:super-secret-pass@example.com/v1",
          },
        },
        { fetch: spyFetch, apiKey: "sk-key", maxRetries: 2, retryBaseDelayMs: 1 },
      );
    } catch (err: unknown) {
      caught = err;
    }

    expect(caught).toMatchObject({
      name: "F10Error",
      code: "INVALID_VALUE",
    });
    expect(String(caught)).not.toContain("super-secret-pass");
    expect(String(caught)).not.toContain("alice");
    expect(fetchCalls).toBe(0);
  });
});
