import { describe, expect, it } from "vitest";

import { F10Error } from "../../src/errors.js";
import type { VideoCheckResult } from "../../src/node/video/check.js";
import {
  VIDEO_ERROR_CODES,
  VideoError,
  isVideoError,
  isVideoErrorCode,
  rehydrateVideoError,
} from "../../src/node/video/errors.js";
import {
  DEFAULT_TRIM_OPTIONS,
  appendWavChunk,
  createSilenceWavPcm16,
  encodeWavPcm16,
  parseWav,
  parseWavHeader,
  parseWavHeaderWithChunk,
  trimAndLevelWav,
  wrapPcm16AsWav,
} from "../../src/node/video/wav.js";

function asciiBytes(text: string): Uint8Array {
  const out = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i += 1) {
    out[i] = text.charCodeAt(i);
  }
  return out;
}

function makeChunk(fourCc: string, payload: Uint8Array, omitOddPad = false): Uint8Array {
  const pad = !omitOddPad && payload.byteLength % 2 === 1 ? 1 : 0;
  const out = new Uint8Array(8 + payload.byteLength + pad);
  out.set(asciiBytes(fourCc), 0);
  const view = new DataView(out.buffer);
  view.setUint32(4, payload.byteLength, true);
  out.set(payload, 8);
  return out;
}

function makeRiff(chunks: readonly Uint8Array[], riffSizeOverride?: number): Uint8Array {
  const bodyLen = chunks.reduce((acc, c) => acc + c.byteLength, 0);
  const out = new Uint8Array(12 + bodyLen);
  out.set(asciiBytes("RIFF"), 0);
  const view = new DataView(out.buffer);
  view.setUint32(4, riffSizeOverride ?? 4 + bodyLen, true);
  out.set(asciiBytes("WAVE"), 8);
  let pos = 12;
  for (const chunk of chunks) {
    out.set(chunk, pos);
    pos += chunk.byteLength;
  }
  return out;
}

function makeFmtPayload(opts: {
  readonly formatTag: number;
  readonly channels: number;
  readonly sampleRate: number;
  readonly bitsPerSample: number;
  readonly extraSize?: number;
  readonly extensibleSubformat?: Uint8Array;
  readonly validBitsPerSample?: number;
  readonly cbSize?: number;
}): Uint8Array {
  const byteDepth = opts.bitsPerSample / 8;
  const blockAlign = opts.channels * byteDepth;
  const byteRate = opts.sampleRate * blockAlign;

  if (opts.formatTag === 0xfffe) {
    const out = new Uint8Array(40);
    const view = new DataView(out.buffer);
    view.setUint16(0, 0xfffe, true);
    view.setUint16(2, opts.channels, true);
    view.setUint32(4, opts.sampleRate, true);
    view.setUint32(8, byteRate, true);
    view.setUint16(12, blockAlign, true);
    view.setUint16(14, opts.bitsPerSample, true);
    view.setUint16(16, opts.cbSize ?? 22, true);
    view.setUint16(18, opts.validBitsPerSample ?? opts.bitsPerSample, true);
    view.setUint32(20, opts.channels === 2 ? 3 : 4, true);
    if (opts.extensibleSubformat !== undefined) {
      out.set(opts.extensibleSubformat, 24);
    }
    return out;
  }

  const size = 16 + (opts.extraSize ?? 0);
  const out = new Uint8Array(size);
  const view = new DataView(out.buffer);
  view.setUint16(0, opts.formatTag, true);
  view.setUint16(2, opts.channels, true);
  view.setUint32(4, opts.sampleRate, true);
  view.setUint32(8, byteRate, true);
  view.setUint16(12, blockAlign, true);
  view.setUint16(14, opts.bitsPerSample, true);
  if ((opts.extraSize ?? 0) >= 2) {
    view.setUint16(16, (opts.extraSize ?? 0) - 2, true);
  }
  return out;
}

function generateSine(
  sampleRate: number,
  durationSec: number,
  freqHz: number,
  amplitude: number,
  channels: 1 | 2 = 1,
): Float32Array {
  const frames = Math.round(sampleRate * durationSec);
  const out = new Float32Array(frames * channels);
  for (let f = 0; f < frames; f += 1) {
    const v = Math.sin((2 * Math.PI * freqHz * f) / sampleRate) * amplitude;
    for (let ch = 0; ch < channels; ch += 1) {
      out[f * channels + ch] = v;
    }
  }
  return out;
}

function expectInvalidWav(bytes: Uint8Array, label: string): void {
  try {
    parseWav(bytes);
    throw new Error(`expected INVALID_WAV for ${label}`);
  } catch (err: unknown) {
    expect(isVideoError(err), `${label} should throw VideoError`).toBe(true);
    if (isVideoError(err)) {
      expect(err.code, label).toBe("INVALID_WAV");
    }
  }
}

describe("VideoError contract", () => {
  it("enforces closed 12-code enum, own-property hygiene, and cross-realm rehydration", () => {
    expect(VIDEO_ERROR_CODES).toHaveLength(12);
    expect(VIDEO_ERROR_CODES).toContain("WORKER_FAILED");
    expect(VIDEO_ERROR_CODES).toContain("VIDEO_RENDER_BLOCKED");
    for (const code of VIDEO_ERROR_CODES) {
      expect(isVideoErrorCode(code)).toBe(true);
    }
    expect(isVideoErrorCode("INVALID_VALUE")).toBe(false);
    expect(isVideoErrorCode(42)).toBe(false);

    const minimal = new VideoError("INVALID_WAV", "bad wav");
    expect(minimal.name).toBe("VideoError");
    expect(minimal.code).toBe("INVALID_WAV");
    expect(minimal.message).toBe("bad wav");
    expect(isVideoError(minimal)).toBe(true);
    expect(Object.hasOwn(minimal, "provider")).toBe(false);
    expect(Object.hasOwn(minimal, "beatKey")).toBe(false);
    expect(Object.hasOwn(minimal, "status")).toBe(false);
    expect(Object.hasOwn(minimal, "cacheHash")).toBe(false);
    expect(Object.hasOwn(minimal, "exitCode")).toBe(false);
    expect(Object.hasOwn(minimal, "workerId")).toBe(false);
    expect(Object.hasOwn(minimal, "checkResult")).toBe(false);

    const sampleCheckResult: VideoCheckResult = {
      hasErrors: true,
      durationSource: "estimate",
      spatialSummary: {
        pageCount: 1,
        nodeCount: 1,
        errorCount: 1,
        warningCount: 0,
        canEmitPdf: false,
        diagnosticsByCode: {},
        pages: [],
      },
      spatialDiagnostics: [],
      videoReport: {
        hasErrors: false,
        errorCount: 0,
        warningCount: 0,
        video: { widthPx: 1920, heightPx: 1080, fps: 30 },
        scenes: [],
        unreferencedTargets: [],
        diagnostics: [],
      },
    };

    const cause = new Error("root");
    const rich = new VideoError("VIDEO_RENDER_BLOCKED", "blocked by errors", {
      provider: "gemini",
      beatKey: "intro",
      status: 429,
      cacheHash: "abc123",
      exitCode: 1,
      workerId: 2,
      checkResult: sampleCheckResult,
      cause,
    });
    expect(rich.provider).toBe("gemini");
    expect(rich.beatKey).toBe("intro");
    expect(rich.status).toBe(429);
    expect(rich.cacheHash).toBe("abc123");
    expect(rich.exitCode).toBe(1);
    expect(rich.workerId).toBe(2);
    expect(rich.checkResult).toBe(sampleCheckResult);
    expect(rich.cause).toBe(cause);

    expect(rehydrateVideoError(rich)).toBe(rich);
    const foreign = {
      name: "VideoError",
      code: "WORKER_FAILED",
      message: "worker crashed",
      workerId: 3,
      exitCode: 17,
      checkResult: sampleCheckResult,
    };
    const rehydrated = rehydrateVideoError(foreign);
    expect(rehydrated).toBeInstanceOf(VideoError);
    expect(rehydrated?.code).toBe("WORKER_FAILED");
    expect(rehydrated?.workerId).toBe(3);
    expect(rehydrated?.exitCode).toBe(17);
    expect(rehydrated?.checkResult).toBe(sampleCheckResult);
    expect(rehydrated?.cause).toBe(foreign);
    expect(Object.hasOwn(rehydrated ?? {}, "status")).toBe(false);
    expect(Object.hasOwn(rehydrated ?? {}, "provider")).toBe(false);

    // Malformed workerId and checkResult (including non-array captionCues) are safely omitted during structural rehydration
    const malformedForeign = {
      name: "VideoError",
      code: "VIDEO_RENDER_BLOCKED",
      message: "bad attrs",
      workerId: -1,
      checkResult: { hasErrors: "yes" },
    };
    const rehydratedMalformed = rehydrateVideoError(malformedForeign);
    expect(rehydratedMalformed).toBeInstanceOf(VideoError);
    expect(Object.hasOwn(rehydratedMalformed ?? {}, "workerId")).toBe(false);
    expect(Object.hasOwn(rehydratedMalformed ?? {}, "checkResult")).toBe(false);

    const badCuesCheckResult = {
      ...sampleCheckResult,
      captionCues: "not-an-array",
    };
    const rehydratedBadCues = rehydrateVideoError({
      name: "VideoError",
      code: "VIDEO_RENDER_BLOCKED",
      message: "bad cues",
      checkResult: badCuesCheckResult,
    });
    expect(Object.hasOwn(rehydratedBadCues ?? {}, "checkResult")).toBe(false);

    const validCuesCheckResult = {
      ...sampleCheckResult,
      captionCues: [{ index: 1, sceneIndex: 0, beatIndex: 0, startSec: 0, endSec: 1, text: "Hi" }],
    };
    const rehydratedValidCues = rehydrateVideoError({
      name: "VideoError",
      code: "VIDEO_RENDER_BLOCKED",
      message: "valid cues",
      checkResult: validCuesCheckResult,
    });
    expect(rehydratedValidCues?.checkResult).toBe(validCuesCheckResult);
    expect(rehydrateVideoError(new Error("plain"))).toBeUndefined();
  });
});

describe("Scenario 1: Strict WAV parsing, non-data chunks, canonical PCM16 encoding, and validation", () => {
  const PCM_GUID = new Uint8Array([
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
  ]);
  const FLOAT_GUID = new Uint8Array([
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
  ]);

  it("round-trips every single 16-bit signed integer with 0-LSB error via parseWav -> encodeWavPcm16", () => {
    const pcmBytes = new Uint8Array(65_536 * 2);
    const pcmView = new DataView(pcmBytes.buffer);
    for (let i = 0; i < 65_536; i += 1) {
      pcmView.setInt16(i * 2, i - 32_768, true);
    }
    const wrapped = wrapPcm16AsWav(pcmBytes, 24_000, 1);
    const parsed = parseWav(wrapped);
    expect(parsed.frameCount).toBe(65_536);
    expect(parsed.sampleRate).toBe(24_000);
    expect(parsed.channels).toBe(1);

    const reencoded = encodeWavPcm16(parsed.samples, parsed.sampleRate, parsed.channels);
    expect(reencoded).toEqual(wrapped);
  });

  it("parses arbitrary chunk order (odd-length JUNK, LIST, fact, bext, data before fmt), subarray offsets, and omitted EOF pad", () => {
    const pcm = new Uint8Array(8);
    const pcmView = new DataView(pcm.buffer);
    pcmView.setInt16(0, -32768, true);
    pcmView.setInt16(2, 0, true);
    pcmView.setInt16(4, 16384, true);
    pcmView.setInt16(6, 32767, true);

    const wav = makeRiff([
      makeChunk("JUNK", new Uint8Array([1, 2, 3])), // odd length -> padded to 4
      makeChunk("LIST", asciiBytes("INFOISFTf10")), // odd length -> padded
      makeChunk("data", pcm),
      makeChunk("fact", new Uint8Array([4, 0, 0, 0])),
      makeChunk(
        "fmt ",
        makeFmtPayload({
          formatTag: 1,
          channels: 2,
          sampleRate: 48_000,
          bitsPerSample: 16,
          extraSize: 2, // 18-byte fmt chunk
        }),
      ),
      makeChunk("bext", new Uint8Array([9, 8, 7]), true), // odd length at exact EOF without pad
    ]);

    // Embed inside a larger buffer with non-zero byteOffset via subarray()
    const padded = new Uint8Array(wav.byteLength + 17);
    padded.fill(0xaa);
    padded.set(wav, 7);
    const slice = padded.subarray(7, 7 + wav.byteLength);

    const header = parseWavHeader(slice);
    expect(header).toEqual({
      sampleRate: 48_000,
      channels: 2,
      bitsPerSample: 16,
      audioFormat: "pcm",
      frameCount: 2,
      dataBytes: 8,
      byteRate: 192_000,
      durationSec: 2 / 48_000,
    });

    const decoded = parseWav(slice);
    expect(decoded.samples[0]).toBe(-1);
    expect(decoded.samples[1]).toBe(0);
    expect(decoded.samples[2]).toBeCloseTo(16384 / 32767, 6);
    expect(decoded.samples[3]).toBe(1);

    const canonical = encodeWavPcm16(decoded.samples, decoded.sampleRate, decoded.channels);
    expect(canonical.byteLength).toBe(44 + 8);
    const canonicalHeader = parseWavHeader(canonical);
    expect(canonicalHeader.durationSec).toBe(canonicalHeader.dataBytes / canonicalHeader.byteRate);
  });

  it("decodes PCM24, PCM32, IEEE float32, WAVE_FORMAT_EXTENSIBLE (PCM & float), and 0-frame empty WAV", () => {
    // PCM24
    const data24 = new Uint8Array([
      0x00,
      0x00,
      0x80, // -8388608 -> -1.0
      0xff,
      0xff,
      0x7f, // +8388607 -> +1.0
    ]);
    const wav24 = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 44_100, bitsPerSample: 24 }),
      ),
      makeChunk("data", data24),
    ]);
    const decoded24 = parseWav(wav24);
    expect(decoded24.samples[0]).toBe(-1);
    expect(decoded24.samples[1]).toBe(1);

    // PCM32
    const data32 = new Uint8Array(8);
    const d32v = new DataView(data32.buffer);
    d32v.setInt32(0, -2_147_483_648, true);
    d32v.setInt32(4, 2_147_483_647, true);
    const wav32 = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 48_000, bitsPerSample: 32 }),
      ),
      makeChunk("data", data32),
    ]);
    const decoded32 = parseWav(wav32);
    expect(decoded32.samples[0]).toBe(-1);
    expect(decoded32.samples[1]).toBe(1);

    // IEEE float32
    const dataF32 = new Uint8Array(8);
    const dfv = new DataView(dataF32.buffer);
    dfv.setFloat32(0, -0.5, true);
    dfv.setFloat32(4, 0.25, true);
    const wavF32 = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 3, channels: 1, sampleRate: 24_000, bitsPerSample: 32 }),
      ),
      makeChunk("data", dataF32),
    ]);
    const decodedF32 = parseWav(wavF32);
    expect(decodedF32.samples[0]).toBe(-0.5);
    expect(decodedF32.samples[1]).toBe(0.25);

    // WAVE_FORMAT_EXTENSIBLE PCM16
    const extPcmData = new Uint8Array(4);
    new DataView(extPcmData.buffer).setInt16(0, 16384, true);
    new DataView(extPcmData.buffer).setInt16(2, -16384, true);
    const wavExtPcm = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({
          formatTag: 0xfffe,
          channels: 2,
          sampleRate: 48_000,
          bitsPerSample: 16,
          extensibleSubformat: PCM_GUID,
        }),
      ),
      makeChunk("data", extPcmData),
    ]);
    const parsedExtPcm = parseWav(wavExtPcm);
    expect(parsedExtPcm.channels).toBe(2);
    expect(parsedExtPcm.frameCount).toBe(1);
    expect(parsedExtPcm.samples[1]).toBe(-0.5);

    // WAVE_FORMAT_EXTENSIBLE float32
    const wavExtFloat = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({
          formatTag: 0xfffe,
          channels: 1,
          sampleRate: 48_000,
          bitsPerSample: 32,
          extensibleSubformat: FLOAT_GUID,
        }),
      ),
      makeChunk("data", dataF32),
    ]);
    expect(parseWavHeader(wavExtFloat).audioFormat).toBe("float");

    // 0-frame empty WAV
    const emptyWav = createSilenceWavPcm16(0, 24_000, 1);
    expect(emptyWav.byteLength).toBe(44);
    const emptyParsed = parseWav(emptyWav);
    expect(emptyParsed.frameCount).toBe(0);
    expect(emptyParsed.durationSec).toBe(0);
    expect(emptyParsed.samples.length).toBe(0);
  });

  it("handles streaming WAV sentinels strictly behind allowStreamingSentinel: true", () => {
    const pcm = new Uint8Array(40);
    new DataView(pcm.buffer).setInt16(0, 1000, true);
    const fmt = makeChunk(
      "fmt ",
      makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
    );
    const list = makeChunk("LIST", asciiBytes("INFOISFTLavf"));
    const dataHeader = new Uint8Array(8 + pcm.byteLength);
    dataHeader.set(asciiBytes("data"), 0);
    new DataView(dataHeader.buffer).setUint32(4, 0xffff_ffff, true);
    dataHeader.set(pcm, 8);
    const streamingWav = makeRiff([fmt, list, dataHeader], 0xffff_ffff);

    // Strict mode MUST reject
    expect(() => parseWavHeader(streamingWav)).toThrowError(VideoError);
    try {
      parseWavHeader(streamingWav);
    } catch (err: unknown) {
      expect(isVideoError(err) && err.code === "INVALID_WAV").toBe(true);
    }

    // Streaming mode MUST accept and extract exact trailing PCM frames
    const info = parseWavHeader(streamingWav, { allowStreamingSentinel: true });
    expect(info.frameCount).toBe(20);
    expect(info.dataBytes).toBe(40);
    const parsed = parseWav(streamingWav, { allowStreamingSentinel: true });
    expect(parsed.frameCount).toBe(20);

    // Also test 0-size data sentinel with trailing bytes
    new DataView(dataHeader.buffer).setUint32(4, 0, true);
    const zeroSentinelWav = makeRiff([fmt, dataHeader], 0);
    expect(() => parseWavHeader(zeroSentinelWav)).toThrowError(VideoError);
    expect(parseWavHeader(zeroSentinelWav, { allowStreamingSentinel: true }).frameCount).toBe(20);
  });

  it("rejects corrupted, truncated, dangling, duplicate, non-finite float, ADPCM, 6-channel, and bad sample-rate WAVs", () => {
    // Bad magic
    expectInvalidWav(new Uint8Array(44), "all zeros");
    // Too short
    expectInvalidWav(new Uint8Array([0x52, 0x49, 0x46, 0x46]), "4 bytes");

    // Truncated RIFF
    const valid = createSilenceWavPcm16(100, 24_000, 1);
    expectInvalidWav(valid.subarray(0, valid.byteLength - 10), "truncated RIFF");

    // Dangling 3-byte trailing header inside RIFF
    const fmt = makeChunk(
      "fmt ",
      makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
    );
    const data = makeChunk("data", new Uint8Array(4));
    expectInvalidWav(makeRiff([fmt, data, new Uint8Array([1, 2, 3])]), "dangling chunk header");

    // Duplicate fmt
    expectInvalidWav(makeRiff([fmt, fmt, data]), "duplicate fmt");
    // Duplicate data
    expectInvalidWav(makeRiff([fmt, data, data]), "duplicate data");

    // Non-finite IEEE float32
    const nanBuf = new Uint8Array(4);
    new DataView(nanBuf.buffer).setFloat32(0, Number.NaN, true);
    expectInvalidWav(
      makeRiff([
        makeChunk(
          "fmt ",
          makeFmtPayload({ formatTag: 3, channels: 1, sampleRate: 24_000, bitsPerSample: 32 }),
        ),
        makeChunk("data", nanBuf),
      ]),
      "NaN float32",
    );

    // ADPCM format tag (0x0002)
    expectInvalidWav(
      makeRiff([
        makeChunk(
          "fmt ",
          makeFmtPayload({ formatTag: 2, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
        ),
        data,
      ]),
      "ADPCM",
    );

    // 6-channel
    expectInvalidWav(
      makeRiff([
        makeChunk(
          "fmt ",
          makeFmtPayload({ formatTag: 1, channels: 6, sampleRate: 48_000, bitsPerSample: 16 }),
        ),
        makeChunk("data", new Uint8Array(12)),
      ]),
      "6-channel",
    );

    // Out-of-range sample rate (4000 Hz)
    expectInvalidWav(
      makeRiff([
        makeChunk(
          "fmt ",
          makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 4_000, bitsPerSample: 16 }),
        ),
        data,
      ]),
      "4000 Hz sample rate",
    );

    // Bad WAVE_FORMAT_EXTENSIBLE SubFormat GUID
    const badGuid = new Uint8Array(16).fill(0x42);
    expectInvalidWav(
      makeRiff([
        makeChunk(
          "fmt ",
          makeFmtPayload({
            formatTag: 0xfffe,
            channels: 1,
            sampleRate: 24_000,
            bitsPerSample: 16,
            extensibleSubformat: badGuid,
          }),
        ),
        data,
      ]),
      "bad extensible GUID",
    );

    // Invalid JS options throw F10Error("INVALID_VALUE")
    expect(() => encodeWavPcm16(new Float32Array([Number.NaN]), 24_000, 1)).toThrowError(F10Error);
    expect(() => createSilenceWavPcm16(-1, 24_000, 1)).toThrowError(F10Error);
  });
});

describe("Scenario 2: Breath-preserving silence trimming, capped RMS leveling, and short/silent clip safety", () => {
  it("trims 300ms lead and 350ms trail dead silence while retaining safety pads and click-free raised-cosine endpoints", () => {
    const sr = 24_000;
    const leadFrames = Math.round(0.3 * sr);
    const breathFrames = Math.round(0.03 * sr); // quiet -45 dBFS breath right before speech
    const speechFrames = Math.round(0.4 * sr);
    const trailFrames = Math.round(0.35 * sr);

    const total = leadFrames + breathFrames + speechFrames + trailFrames;
    const samples = new Float32Array(total);

    // Quiet onset breath (-46 dBFS, below -42 dBFS threshold, should be preserved inside 35ms lead pad!)
    const breathAmp = 10 ** (-46 / 20) * Math.SQRT2;
    for (let i = 0; i < breathFrames; i += 1) {
      samples[leadFrames + i] = Math.sin((2 * Math.PI * 300 * i) / sr) * breathAmp;
    }

    // Active speech (-20 dBFS RMS sine wave)
    const speechAmp = 10 ** (-20 / 20) * Math.SQRT2;
    for (let i = 0; i < speechFrames; i += 1) {
      samples[leadFrames + breathFrames + i] = Math.sin((2 * Math.PI * 440 * i) / sr) * speechAmp;
    }

    const res = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: total,
      durationSec: total / sr,
      samples,
    });

    // Dead silence trimmed, safety pads preserved (300ms + 30ms breath - 35ms pad = ~295ms lead trimmed)
    expect(res.trimmedLeadSec).toBeGreaterThan(0.25);
    expect(res.trimmedLeadSec).toBeLessThan(0.32);
    expect(res.trimmedTrailSec).toBeGreaterThan(0.28);
    expect(res.trimmedTrailSec).toBeLessThan(0.33);
    expect(res.durationSec).toBeCloseTo(
      res.rawDurationSec - res.trimmedLeadSec - res.trimmedTrailSec,
      6,
    );

    // Click-free raised-cosine fade endpoints
    expect(res.audio.samples[0]).toBe(0);
    expect(res.audio.samples[res.audio.samples.length - 1]).toBe(0);

    // Verify canonical encoded WAV matches reported duration
    const header = parseWavHeader(res.wavBytes);
    expect(header.frameCount).toBe(res.audio.frameCount);
    expect(header.durationSec).toBe(res.durationSec);
  });

  it("handles very short 15ms and <10ms clips without fade overlap or corruption", () => {
    const sr = 24_000;
    // 15ms clip (shorter than 10ms fadeIn + 15ms fadeOut = 25ms)
    const samples15 = generateSine(sr, 0.015, 440, 0.2, 2);
    const res15 = trimAndLevelWav({
      sampleRate: sr,
      channels: 2,
      bitsPerSample: 16,
      frameCount: samples15.length / 2,
      durationSec: 0.015,
      samples: samples15,
    });
    expect(res15.audio.frameCount).toBe(samples15.length / 2);
    expect(res15.audio.samples[0]).toBe(0);
    expect(res15.audio.samples[1]).toBe(0);
    expect(res15.audio.samples[res15.audio.samples.length - 2]).toBe(0);
    expect(res15.audio.samples[res15.audio.samples.length - 1]).toBe(0);
    for (const s of res15.audio.samples) {
      expect(Number.isFinite(s)).toBe(true);
    }

    // 4ms clip (< 10ms default windowMs)
    const samples4 = generateSine(sr, 0.004, 440, 0.2, 1);
    const res4 = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: samples4.length,
      durationSec: samples4.length / sr,
      samples: samples4,
    });
    expect(res4.audio.frameCount).toBe(samples4.length);
    expect(res4.audio.samples[0]).toBe(0);
    expect(res4.audio.samples[res4.audio.samples.length - 1]).toBe(0);
  });

  it("levels low (-28 dBFS) and loud (-10 dBFS with high peak) clips within ±4 dB and -1.0 dBFS peak ceiling", () => {
    const sr = 24_000;

    // Low -28 dBFS RMS clip -> should boost by exactly +4 dB (clamped by maxGainDb)
    const lowAmp = 10 ** (-28 / 20) * Math.SQRT2;
    const lowSamples = generateSine(sr, 0.3, 440, lowAmp, 1);
    const lowRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: lowSamples.length,
      durationSec: 0.3,
      samples: lowSamples,
    });
    expect(lowRes.activeRmsDbfs).toBeCloseTo(-28, 0);
    expect(lowRes.appliedGainDb).toBeCloseTo(DEFAULT_TRIM_OPTIONS.maxGainDb, 3);

    // Loud -10 dBFS RMS clip -> should attenuate by -4 dB (clamped)
    const loudAmp = 10 ** (-10 / 20) * Math.SQRT2;
    const loudSamples = generateSine(sr, 0.3, 440, loudAmp, 1);
    const loudRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: loudSamples.length,
      durationSec: 0.3,
      samples: loudSamples,
    });
    expect(loudRes.activeRmsDbfs).toBeCloseTo(-10, 0);
    expect(loudRes.appliedGainDb).toBeCloseTo(-DEFAULT_TRIM_OPTIONS.maxGainDb, 3);

    // Low-RMS clip (-26 dBFS) with a sharp -1.5 dBFS peak spike -> boost capped to +0.5 dB so peak <= -1.0 dBFS
    const spikyAmp = 10 ** (-26 / 20) * Math.SQRT2;
    const spiky = generateSine(sr, 0.3, 440, spikyAmp, 1);
    spiky[Math.floor(spiky.length / 2)] = 10 ** (-1.5 / 20);
    const spikyRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: spiky.length,
      durationSec: 0.3,
      samples: spiky,
    });
    expect(spikyRes.appliedGainDb).toBeCloseTo(0.5, 2);
    let maxPeak = 0;
    for (const s of spikyRes.audio.samples) {
      const a = Math.abs(s);
      if (a > maxPeak) maxPeak = a;
    }
    expect(20 * Math.log10(maxPeak)).toBeLessThanOrEqual(-0.99);
  });

  it("preserves all-silent, sub-threshold quiet, and 0-frame clips untrimmed at 0 dB gain", () => {
    const sr = 24_000;
    const silent = new Float32Array(sr / 2);
    const silentRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: silent.length,
      durationSec: 0.5,
      samples: silent,
    });
    expect(silentRes.durationSec).toBe(0.5);
    expect(silentRes.trimmedLeadSec).toBe(0);
    expect(silentRes.trimmedTrailSec).toBe(0);
    expect(silentRes.appliedGainDb).toBe(0);
    expect(silentRes.activeRmsDbfs).toBe(-120);

    // Sub--50 dBFS quiet clip (also below -42 dBFS trim threshold)
    const quietAmp = 10 ** (-55 / 20) * Math.SQRT2;
    const quiet = generateSine(sr, 0.4, 440, quietAmp, 1);
    const quietRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: quiet.length,
      durationSec: 0.4,
      samples: quiet,
    });
    expect(quietRes.durationSec).toBe(0.4);
    expect(quietRes.appliedGainDb).toBe(0);
    expect(quietRes.activeRmsDbfs).toBeCloseTo(-55, 0);

    // 0-frame clip
    const emptyRes = trimAndLevelWav({
      sampleRate: sr,
      channels: 1,
      bitsPerSample: 16,
      frameCount: 0,
      durationSec: 0,
      samples: new Float32Array(0),
    });
    expect(emptyRes.durationSec).toBe(0);
    expect(emptyRes.appliedGainDb).toBe(0);
    expect(emptyRes.activeRmsDbfs).toBe(-120);
  });

  it("appends and extracts word-aligned custom RIFF chunks without altering PCM audio and rejects invalid or duplicate chunk IDs", () => {
    const samples = generateSine(24_000, 0.1, 440, 0.25, 1);
    const baseWav = encodeWavPcm16(samples, 24_000, 1);

    // Even-length and odd-length payloads both round-trip byte-for-byte with even RIFF container alignment
    for (const text of ['{"schemaVersion":1,"ok":true}', '{"schemaVersion":1,"ok":123}']) {
      const payload = Buffer.from(text, "utf8");
      const withChunk = appendWavChunk(baseWav, "f10m", payload);
      expect(withChunk.byteLength % 2).toBe(0);

      const parsed = parseWavHeaderWithChunk(withChunk, "f10m", { allowStreamingSentinel: false });
      expect(parsed.header.frameCount).toBe(samples.length);
      expect(parsed.chunk).toBeDefined();
      expect(Buffer.from(parsed.chunk ?? new Uint8Array()).toString("utf8")).toBe(text);

      // Standard parseWav ignores the custom chunk and decodes identical PCM samples
      const decodedBase = parseWav(baseWav, { allowStreamingSentinel: false });
      const decodedWithChunk = parseWav(withChunk, { allowStreamingSentinel: false });
      expect(decodedWithChunk.frameCount).toBe(decodedBase.frameCount);
      expect(decodedWithChunk.samples).toEqual(decodedBase.samples);

      // Appending the same chunkId a second time fails fast
      expect(() => appendWavChunk(withChunk, "f10m", payload)).toThrow(F10Error);
    }

    // Missing chunk returns chunk: undefined cleanly
    const noChunk = parseWavHeaderWithChunk(baseWav, "f10m", { allowStreamingSentinel: false });
    expect(noChunk.chunk).toBeUndefined();

    // Appending onto a WAV whose trailing odd chunk omitted its pad byte inserts the required alignment byte
    const oddTrailingWav = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
      ),
      makeChunk("data", new Uint8Array(4)),
      makeChunk("JUNK", new Uint8Array([0x41, 0x42, 0x43]), true),
    ]);
    expect(oddTrailingWav.byteLength % 2).toBe(1);
    const aligned = appendWavChunk(oddTrailingWav, "f10m", Buffer.from("{}", "utf8"));
    expect(aligned.byteLength % 2).toBe(0);
    const alignedParsed = parseWavHeaderWithChunk(aligned, "f10m", {
      allowStreamingSentinel: false,
    });
    expect(Buffer.from(alignedParsed.chunk ?? new Uint8Array()).toString("utf8")).toBe("{}");

    // Duplicate custom chunk in raw WAV fails with INVALID_WAV
    const dupChunkWav = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
      ),
      makeChunk("data", new Uint8Array(4)),
      makeChunk("f10m", Buffer.from("{}", "utf8")),
      makeChunk("f10m", Buffer.from("{}", "utf8")),
    ]);
    expect(() =>
      parseWavHeaderWithChunk(dupChunkWav, "f10m", { allowStreamingSentinel: false }),
    ).toThrow(VideoError);

    // Reserved or malformed chunk IDs reject with F10Error
    for (const badId of ["RIFF", "WAVE", "fmt ", "data", "abc", "abcde", "f1\x00m"]) {
      expect(() => appendWavChunk(baseWav, badId, new Uint8Array(2))).toThrow(F10Error);
      expect(() => parseWavHeaderWithChunk(baseWav, badId)).toThrow(F10Error);
    }
  });
});
