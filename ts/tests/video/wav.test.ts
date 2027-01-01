import { describe, expect, it } from "vitest";

import { F10Error } from "../../src/errors.js";
import {
  VIDEO_ERROR_CODES,
  VideoError,
  isVideoError,
  isVideoErrorCode,
  rehydrateVideoError,
} from "../../src/node/video/errors.js";
import type { VideoCheckResult } from "../../src/node/video/types.js";
import {
  MAX_SAMPLE_RATE,
  MIN_SAMPLE_RATE,
  assertValidSampleRate,
  createSilenceWavPcm16,
  encodeWavFloat32,
  parseWav,
  parseWavHeader,
} from "../../src/node/video/wav.js";
import { encodeWavPcm16 } from "./wav-helpers.js";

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
  it("enforces closed 7-code enum (incl. VIDEO_ABORTED), own-property hygiene, and cross-realm rehydration", () => {
    expect(VIDEO_ERROR_CODES).toEqual([
      "INVALID_WAV",
      "AUDIO_FILE_NOT_FOUND",
      "FFMPEG_NOT_FOUND",
      "FFMPEG_FAILED",
      "WORKER_FAILED",
      "VIDEO_ABORTED",
      "VIDEO_RENDER_BLOCKED",
    ]);
    expect(VIDEO_ERROR_CODES).toHaveLength(7);
    for (const code of VIDEO_ERROR_CODES) {
      expect(isVideoErrorCode(code)).toBe(true);
    }
    for (const removedCode of [
      "TTS_AUTH_MISSING",
      "TTS_REQUEST_FAILED",
      "TTS_TIMEOUT",
      "TTS_INVALID_RESPONSE",
      "TTS_CACHE_MISS",
      "TTS_CACHE_CORRUPT",
      "INVALID_VALUE",
      42,
    ]) {
      expect(isVideoErrorCode(removedCode)).toBe(false);
    }

    const minimal = new VideoError("INVALID_WAV", "bad wav");
    expect(minimal.name).toBe("VideoError");
    expect(minimal.code).toBe("INVALID_WAV");
    expect(minimal.message).toBe("bad wav");
    expect(isVideoError(minimal)).toBe(true);
    expect(Object.hasOwn(minimal, "beatKey")).toBe(false);
    expect(Object.hasOwn(minimal, "exitCode")).toBe(false);
    expect(Object.hasOwn(minimal, "workerId")).toBe(false);
    expect(Object.hasOwn(minimal, "checkResult")).toBe(false);

    const sampleCheckResult: VideoCheckResult = {
      hasErrors: true,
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
      beatKey: "intro",
      exitCode: 1,
      workerId: 2,
      checkResult: sampleCheckResult,
      cause,
    });
    expect(rich.beatKey).toBe("intro");
    expect(rich.exitCode).toBe(1);
    expect(rich.workerId).toBe(2);
    expect(rich.checkResult).toBe(sampleCheckResult);
    expect(rich.cause).toBe(cause);

    expect(rehydrateVideoError(rich)).toBe(rich);
    const foreign = {
      name: "VideoError",
      code: "VIDEO_RENDER_BLOCKED",
      message: "blocked",
      beatKey: "b0",
      workerId: 3,
      exitCode: 17,
      checkResult: sampleCheckResult,
      // Obsolete fields from older builds must NOT be copied onto rehydrated VideoError
      provider: "gemini",
      status: 429,
      cacheHash: "abc123",
    };
    const rehydrated = rehydrateVideoError(foreign);
    expect(rehydrated).toBeInstanceOf(VideoError);
    expect(rehydrated?.code).toBe("VIDEO_RENDER_BLOCKED");
    expect(rehydrated?.beatKey).toBe("b0");
    expect(rehydrated?.workerId).toBe(3);
    expect(rehydrated?.exitCode).toBe(17);
    expect(rehydrated?.checkResult).toBe(sampleCheckResult);
    expect(rehydrated?.cause).toBe(foreign);
    expect(Object.hasOwn(rehydrated ?? {}, "provider")).toBe(false);
    expect(Object.hasOwn(rehydrated ?? {}, "status")).toBe(false);
    expect(Object.hasOwn(rehydrated ?? {}, "cacheHash")).toBe(false);

    // VIDEO_ABORTED rehydrates cleanly
    const abortedRehydrated = rehydrateVideoError({
      name: "VideoError",
      code: "VIDEO_ABORTED",
      message: "cancelled",
    });
    expect(abortedRehydrated).toBeInstanceOf(VideoError);
    expect(abortedRehydrated?.code).toBe("VIDEO_ABORTED");
    expect(abortedRehydrated?.message).toBe("cancelled");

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

describe("Strict WAV parsing, float32 encoding, silence generation, and validation", () => {
  const PCM_GUID = new Uint8Array([
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
  ]);
  const FLOAT_GUID = new Uint8Array([
    0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
  ]);

  it("round-trips every single 16-bit signed integer with 0-LSB error via parseWav -> encodeWavPcm16 test helper", () => {
    const pcmBytes = new Uint8Array(65_536 * 2);
    const pcmView = new DataView(pcmBytes.buffer);
    for (let i = 0; i < 65_536; i += 1) {
      pcmView.setInt16(i * 2, i - 32_768, true);
    }
    const wrapped = makeRiff([
      makeChunk(
        "fmt ",
        makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
      ),
      makeChunk("data", pcmBytes),
    ]);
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
    const floatWav = encodeWavFloat32(new Float32Array([-0.5, 0.25, -0, 1.5]), 24_000, 2);
    const floatHeader = parseWavHeader(floatWav);
    expect(floatHeader).toEqual({
      sampleRate: 24_000,
      channels: 2,
      bitsPerSample: 32,
      audioFormat: "float",
      frameCount: 2,
      dataBytes: 16,
      byteRate: 192_000,
      durationSec: 2 / 24_000,
    });
    const decodedF32 = parseWav(floatWav);
    expect(decodedF32.samples[0]).toBe(-0.5);
    expect(decodedF32.samples[1]).toBe(0.25);
    expect(Object.is(decodedF32.samples[2], 0)).toBe(true);
    expect(decodedF32.samples[3]).toBe(1.5);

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
    const dataF32 = new Uint8Array(8);
    const dfv = new DataView(dataF32.buffer);
    dfv.setFloat32(0, -0.5, true);
    dfv.setFloat32(4, 0.25, true);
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

  it("rejects streaming sentinels, corrupted, truncated, dangling, duplicate, non-finite float, ADPCM, 6-channel, and bad sample-rate WAVs", () => {
    // Bad magic
    expectInvalidWav(new Uint8Array(44), "all zeros");
    // Too short
    expectInvalidWav(new Uint8Array([0x52, 0x49, 0x46, 0x46]), "4 bytes");

    // Truncated RIFF
    const valid = createSilenceWavPcm16(100, 24_000, 1);
    expectInvalidWav(valid.subarray(0, valid.byteLength - 10), "truncated RIFF");

    // Streaming sentinel RIFF/data sizes are strictly rejected
    const fmt = makeChunk(
      "fmt ",
      makeFmtPayload({ formatTag: 1, channels: 1, sampleRate: 24_000, bitsPerSample: 16 }),
    );
    const pcm40 = new Uint8Array(40);
    const sentinelData = new Uint8Array(8 + pcm40.byteLength);
    sentinelData.set(asciiBytes("data"), 0);
    new DataView(sentinelData.buffer).setUint32(4, 0xffff_ffff, true);
    sentinelData.set(pcm40, 8);
    expectInvalidWav(makeRiff([fmt, sentinelData], 0xffff_ffff), "streaming sentinel");

    // Dangling 3-byte trailing header inside RIFF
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
    expect(MIN_SAMPLE_RATE).toBe(8_000);
    expect(MAX_SAMPLE_RATE).toBe(192_000);
    expect(assertValidSampleRate(48_000, "test sampleRate")).toBe(48_000);
    expect(() => assertValidSampleRate(4_000, "test sampleRate")).toThrowError(F10Error);
    expect(() => assertValidSampleRate(192_001, "test sampleRate")).toThrowError(F10Error);
    expect(() => encodeWavFloat32(new Float32Array([Number.NaN]), 24_000, 1)).toThrowError(
      F10Error,
    );
    expect(() => createSilenceWavPcm16(-1, 24_000, 1)).toThrowError(F10Error);
  });
});
