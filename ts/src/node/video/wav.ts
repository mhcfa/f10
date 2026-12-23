/**
 * Pure-TypeScript RIFF/WAVE PCM parser, canonical 44-byte PCM16 encoder, raw PCM16 wrapper,
 * breath-preserving sample-level silence trimmer, and capped fixed-target RMS leveler.
 */

import { F10Error, formatUnknownValue } from "../../errors.js";
import { assertPlainOptions, getOwnProperty, keysOf } from "../../validate.js";
import { normalizeZero } from "../../video/easing.js";
import { VideoError } from "./errors.js";

const MIN_SAMPLE_RATE = 8_000;
const MAX_SAMPLE_RATE = 192_000;
const MAX_RIFF_SIZE = 0xffff_ffff;
const STREAMING_SENTINEL_U32 = 0xffff_ffff;
const STREAMING_SENTINEL_I32 = 0x7fff_ffff;
const SILENCE_RMS_FLOOR_DBFS = -120;

const WAVE_FORMAT_PCM = 1;
const WAVE_FORMAT_IEEE_FLOAT = 3;
const WAVE_FORMAT_EXTENSIBLE = 0xfffe;

const SUBFORMAT_GUID_PCM = new Uint8Array([
  0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
]);
const SUBFORMAT_GUID_IEEE_FLOAT = new Uint8Array([
  0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
]);

export const DEFAULT_TRIM_OPTIONS = {
  thresholdDbfs: -42,
  windowMs: 10,
  hopMs: 5,
  padStartMs: 35,
  padEndMs: 50,
  fadeInMs: 10,
  fadeOutMs: 15,
  targetRmsDbfs: -20,
  maxGainDb: 4,
  minLevelRmsDbfs: -50,
  peakCeilingDbfs: -1,
} as const;

export interface WavHeaderInfo {
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly bitsPerSample: 16 | 24 | 32;
  readonly audioFormat: "pcm" | "float";
  readonly frameCount: number;
  readonly dataBytes: number;
  readonly byteRate: number;
  readonly durationSec: number;
}

export interface WavAudio {
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly bitsPerSample: 16;
  readonly frameCount: number;
  readonly durationSec: number;
  readonly samples: Float32Array;
}

export interface ParseWavOptions {
  readonly allowStreamingSentinel?: boolean;
}

export interface TrimAndLevelResult {
  readonly audio: WavAudio;
  readonly wavBytes: Uint8Array;
  readonly rawDurationSec: number;
  readonly durationSec: number;
  readonly activeRmsDbfs: number;
  readonly appliedGainDb: number;
  readonly trimmedLeadSec: number;
  readonly trimmedTrailSec: number;
}

const PARSE_WAV_OPTION_KEYS = keysOf<ParseWavOptions>({
  allowStreamingSentinel: true,
});

export interface WavHeaderWithChunk {
  readonly header: WavHeaderInfo;
  readonly chunk?: Uint8Array;
}

const RESERVED_RIFF_CHUNK_IDS = new Set(["RIFF", "WAVE", "fmt ", "data"]);

function assertValidCustomChunkId(chunkId: string, context: string): void {
  if (
    typeof chunkId !== "string" ||
    chunkId.length !== 4 ||
    !/^[\x20-\x7e]{4}$/.test(chunkId) ||
    RESERVED_RIFF_CHUNK_IDS.has(chunkId)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} chunkId must be a 4-character printable ASCII FourCC (not RIFF/WAVE/fmt /data), got ${formatUnknownValue(chunkId)}`,
    );
  }
}

interface ParsedWavLayout {
  readonly header: WavHeaderInfo;
  readonly dataOffset: number;
  readonly blockAlign: number;
  readonly riffEnd: number;
  readonly chunk?: Uint8Array;
}

function readFourCc(bytes: Uint8Array, offset: number): string {
  return String.fromCharCode(
    bytes[offset] ?? 0,
    bytes[offset + 1] ?? 0,
    bytes[offset + 2] ?? 0,
    bytes[offset + 3] ?? 0,
  );
}

function writeFourCc(bytes: Uint8Array, offset: number, fourCc: string): void {
  bytes[offset] = fourCc.charCodeAt(0);
  bytes[offset + 1] = fourCc.charCodeAt(1);
  bytes[offset + 2] = fourCc.charCodeAt(2);
  bytes[offset + 3] = fourCc.charCodeAt(3);
}

function guidEquals(bytes: Uint8Array, offset: number, expected: Uint8Array): boolean {
  for (let i = 0; i < 16; i += 1) {
    if (bytes[offset + i] !== expected[i]) {
      return false;
    }
  }
  return true;
}

function assertValidSampleRate(sampleRate: unknown, context: string): number {
  if (
    typeof sampleRate !== "number" ||
    !Number.isSafeInteger(sampleRate) ||
    sampleRate < MIN_SAMPLE_RATE ||
    sampleRate > MAX_SAMPLE_RATE
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} sampleRate (${formatUnknownValue(sampleRate)}) must be an integer in [${MIN_SAMPLE_RATE}, ${MAX_SAMPLE_RATE}]`,
    );
  }
  return sampleRate;
}

function assertValidChannels(channels: unknown, context: string): 1 | 2 {
  if (channels !== 1 && channels !== 2) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} channels (${formatUnknownValue(channels)}) must be 1 or 2`,
    );
  }
  return channels;
}

function parseAllowStreamingSentinel(options: unknown): boolean {
  const validated = assertPlainOptions(options, "parseWav options", PARSE_WAV_OPTION_KEYS);
  if (validated === undefined) {
    return false;
  }
  const raw = getOwnProperty(validated, "allowStreamingSentinel");
  if (raw === undefined) {
    return false;
  }
  if (typeof raw !== "boolean") {
    throw new F10Error("INVALID_VALUE", "parseWav allowStreamingSentinel option must be a boolean");
  }
  return raw;
}

function parseWavLayout(
  bytes: Uint8Array,
  allowStreamingSentinel: boolean,
  extractChunkId?: string,
): ParsedWavLayout {
  if (!(bytes instanceof Uint8Array)) {
    throw new F10Error("INVALID_VALUE", "WAV input must be a Uint8Array");
  }
  if (bytes.byteLength < 12) {
    throw new VideoError("INVALID_WAV", `WAV buffer too short (${bytes.byteLength} bytes)`);
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (readFourCc(bytes, 0) !== "RIFF" || readFourCc(bytes, 8) !== "WAVE") {
    throw new VideoError("INVALID_WAV", "missing RIFF/WAVE header magic");
  }

  const riffSize = view.getUint32(4, true);
  let riffEnd: number;
  const isRiffSentinel =
    allowStreamingSentinel &&
    (riffSize === STREAMING_SENTINEL_U32 || riffSize === STREAMING_SENTINEL_I32 || riffSize === 0);

  if (isRiffSentinel) {
    riffEnd = bytes.byteLength;
  } else {
    if (riffSize < 4) {
      throw new VideoError("INVALID_WAV", `invalid RIFF chunk size (${riffSize})`);
    }
    const declaredEnd = 8 + riffSize;
    if (declaredEnd > bytes.byteLength) {
      throw new VideoError(
        "INVALID_WAV",
        `truncated RIFF payload: declared ${declaredEnd} bytes, got ${bytes.byteLength}`,
      );
    }
    riffEnd = declaredEnd;
  }

  let fmtSampleRate: number | undefined;
  let fmtChannels: 1 | 2 | undefined;
  let fmtBitsPerSample: 16 | 24 | 32 | undefined;
  let fmtAudioFormat: "pcm" | "float" | undefined;
  let fmtBlockAlign: number | undefined;
  let fmtByteRate: number | undefined;
  let hasFmt = false;

  let dataOffset: number | undefined;
  let dataBytes: number | undefined;
  let hasData = false;
  let extractedChunk: Uint8Array | undefined;

  let offset = 12;
  while (offset < riffEnd) {
    if (riffEnd - offset < 8) {
      throw new VideoError(
        "INVALID_WAV",
        `dangling ${riffEnd - offset}-byte trailing RIFF chunk header at offset ${offset}`,
      );
    }

    const chunkId = readFourCc(bytes, offset);
    const chunkSize = view.getUint32(offset + 4, true);
    const chunkDataStart = offset + 8;

    let effectiveChunkSize = chunkSize;
    let nextOffset: number;

    const isStreamingDataSentinel =
      chunkId === "data" &&
      allowStreamingSentinel &&
      (chunkSize === STREAMING_SENTINEL_U32 ||
        chunkSize === STREAMING_SENTINEL_I32 ||
        (chunkSize === 0 && chunkDataStart < riffEnd));

    if (isStreamingDataSentinel) {
      effectiveChunkSize = riffEnd - chunkDataStart;
      nextOffset = riffEnd;
    } else {
      if (chunkDataStart + chunkSize > riffEnd) {
        throw new VideoError(
          "INVALID_WAV",
          `truncated "${chunkId}" chunk at offset ${offset}: declared ${chunkSize} bytes, ${riffEnd - chunkDataStart} available`,
        );
      }
      if (chunkSize % 2 === 1) {
        // Tolerate omitted odd-byte pad only at exact RIFF container end.
        nextOffset =
          chunkDataStart + chunkSize === riffEnd ? riffEnd : chunkDataStart + chunkSize + 1;
      } else {
        nextOffset = chunkDataStart + chunkSize;
      }
    }

    if (chunkId === "fmt ") {
      if (hasFmt) {
        throw new VideoError("INVALID_WAV", 'duplicate "fmt " chunk in WAV');
      }
      if (effectiveChunkSize < 16) {
        throw new VideoError(
          "INVALID_WAV",
          `invalid "fmt " chunk size (${effectiveChunkSize} < 16)`,
        );
      }

      const formatTag = view.getUint16(chunkDataStart, true);
      const rawChannels = view.getUint16(chunkDataStart + 2, true);
      const sampleRate = view.getUint32(chunkDataStart + 4, true);
      const byteRate = view.getUint32(chunkDataStart + 8, true);
      const blockAlign = view.getUint16(chunkDataStart + 12, true);
      const rawBitsPerSample = view.getUint16(chunkDataStart + 14, true);

      if (rawChannels !== 1 && rawChannels !== 2) {
        throw new VideoError(
          "INVALID_WAV",
          `unsupported WAV channel count ${rawChannels} (expected 1 or 2)`,
        );
      }
      if (sampleRate < MIN_SAMPLE_RATE || sampleRate > MAX_SAMPLE_RATE) {
        throw new VideoError(
          "INVALID_WAV",
          `unsupported WAV sample rate ${sampleRate} Hz (expected [${MIN_SAMPLE_RATE}, ${MAX_SAMPLE_RATE}])`,
        );
      }

      let audioFormat: "pcm" | "float";
      let bitsPerSample: 16 | 24 | 32;

      if (formatTag === WAVE_FORMAT_PCM) {
        if (rawBitsPerSample !== 16 && rawBitsPerSample !== 24 && rawBitsPerSample !== 32) {
          throw new VideoError(
            "INVALID_WAV",
            `unsupported PCM bit depth ${rawBitsPerSample} (expected 16, 24, or 32)`,
          );
        }
        audioFormat = "pcm";
        bitsPerSample = rawBitsPerSample;
      } else if (formatTag === WAVE_FORMAT_IEEE_FLOAT) {
        if (rawBitsPerSample !== 32) {
          throw new VideoError(
            "INVALID_WAV",
            `unsupported IEEE float bit depth ${rawBitsPerSample} (expected 32)`,
          );
        }
        audioFormat = "float";
        bitsPerSample = 32;
      } else if (formatTag === WAVE_FORMAT_EXTENSIBLE) {
        if (effectiveChunkSize < 40) {
          throw new VideoError(
            "INVALID_WAV",
            `WAVE_FORMAT_EXTENSIBLE "fmt " chunk too short (${effectiveChunkSize} < 40)`,
          );
        }
        const cbSize = view.getUint16(chunkDataStart + 16, true);
        if (cbSize < 22) {
          throw new VideoError(
            "INVALID_WAV",
            `WAVE_FORMAT_EXTENSIBLE cbSize (${cbSize}) must be >= 22`,
          );
        }
        const validBitsPerSample = view.getUint16(chunkDataStart + 18, true);
        if (validBitsPerSample > rawBitsPerSample) {
          throw new VideoError(
            "INVALID_WAV",
            `WAVE_FORMAT_EXTENSIBLE validBitsPerSample (${validBitsPerSample}) exceeds bitsPerSample (${rawBitsPerSample})`,
          );
        }
        const guidOffset = chunkDataStart + 24;
        if (guidEquals(bytes, guidOffset, SUBFORMAT_GUID_PCM)) {
          if (rawBitsPerSample !== 16 && rawBitsPerSample !== 24 && rawBitsPerSample !== 32) {
            throw new VideoError(
              "INVALID_WAV",
              `unsupported extensible PCM bit depth ${rawBitsPerSample} (expected 16, 24, or 32)`,
            );
          }
          audioFormat = "pcm";
          bitsPerSample = rawBitsPerSample;
        } else if (guidEquals(bytes, guidOffset, SUBFORMAT_GUID_IEEE_FLOAT)) {
          if (rawBitsPerSample !== 32) {
            throw new VideoError(
              "INVALID_WAV",
              `unsupported extensible IEEE float bit depth ${rawBitsPerSample} (expected 32)`,
            );
          }
          audioFormat = "float";
          bitsPerSample = 32;
        } else {
          throw new VideoError("INVALID_WAV", "unsupported WAVE_FORMAT_EXTENSIBLE SubFormat GUID");
        }
      } else {
        throw new VideoError(
          "INVALID_WAV",
          `unsupported WAV audio format tag 0x${formatTag.toString(16)}`,
        );
      }

      const expectedBlockAlign = rawChannels * (bitsPerSample / 8);
      if (blockAlign !== expectedBlockAlign) {
        throw new VideoError(
          "INVALID_WAV",
          `invalid WAV blockAlign ${blockAlign} (expected ${expectedBlockAlign})`,
        );
      }
      const expectedByteRate = sampleRate * expectedBlockAlign;
      if (byteRate !== expectedByteRate) {
        throw new VideoError(
          "INVALID_WAV",
          `invalid WAV byteRate ${byteRate} (expected ${expectedByteRate})`,
        );
      }

      fmtSampleRate = sampleRate;
      fmtChannels = rawChannels;
      fmtBitsPerSample = bitsPerSample;
      fmtAudioFormat = audioFormat;
      fmtBlockAlign = blockAlign;
      fmtByteRate = byteRate;
      hasFmt = true;
    } else if (chunkId === "data") {
      if (hasData) {
        throw new VideoError("INVALID_WAV", 'duplicate "data" chunk in WAV');
      }
      dataOffset = chunkDataStart;
      dataBytes = effectiveChunkSize;
      hasData = true;
    } else if (extractChunkId !== undefined && chunkId === extractChunkId) {
      if (extractedChunk !== undefined) {
        throw new VideoError("INVALID_WAV", `duplicate "${extractChunkId}" chunk in WAV`);
      }
      extractedChunk = bytes.subarray(chunkDataStart, chunkDataStart + effectiveChunkSize);
    }

    offset = nextOffset;
  }

  if (
    !hasFmt ||
    fmtSampleRate === undefined ||
    fmtChannels === undefined ||
    fmtBitsPerSample === undefined ||
    fmtAudioFormat === undefined ||
    fmtBlockAlign === undefined ||
    fmtByteRate === undefined
  ) {
    throw new VideoError("INVALID_WAV", 'WAV is missing required "fmt " chunk');
  }
  if (!hasData || dataOffset === undefined || dataBytes === undefined) {
    throw new VideoError("INVALID_WAV", 'WAV is missing required "data" chunk');
  }
  if (dataBytes % fmtBlockAlign !== 0) {
    throw new VideoError(
      "INVALID_WAV",
      `WAV data length (${dataBytes} bytes) is not aligned to blockAlign (${fmtBlockAlign} bytes)`,
    );
  }

  const frameCount = dataBytes / fmtBlockAlign;
  const durationSec = normalizeZero(dataBytes / fmtByteRate);

  return {
    header: {
      sampleRate: fmtSampleRate,
      channels: fmtChannels,
      bitsPerSample: fmtBitsPerSample,
      audioFormat: fmtAudioFormat,
      frameCount,
      dataBytes,
      byteRate: fmtByteRate,
      durationSec,
    },
    dataOffset,
    blockAlign: fmtBlockAlign,
    riffEnd,
    ...(extractedChunk !== undefined ? { chunk: extractedChunk } : {}),
  };
}

/**
 * Parses and strictly validates RIFF/WAVE header metadata without decoding sample frames.
 */
export function parseWavHeader(bytes: Uint8Array, options?: ParseWavOptions): WavHeaderInfo {
  const allowStreamingSentinel = parseAllowStreamingSentinel(options);
  return parseWavLayout(bytes, allowStreamingSentinel).header;
}

/**
 * Parses and strictly validates RIFF/WAVE header metadata while extracting a single optional
 * custom RIFF chunk (`chunkId`) in one pass. Rejects duplicate occurrences of `chunkId`.
 *
 * @internal
 */
export function parseWavHeaderWithChunk(
  bytes: Uint8Array,
  chunkId: string,
  options?: ParseWavOptions,
): WavHeaderWithChunk {
  assertValidCustomChunkId(chunkId, "parseWavHeaderWithChunk");
  const allowStreamingSentinel = parseAllowStreamingSentinel(options);
  const layout = parseWavLayout(bytes, allowStreamingSentinel, chunkId);
  return {
    header: layout.header,
    ...(layout.chunk !== undefined ? { chunk: layout.chunk } : {}),
  };
}

/**
 * Appends a single word-aligned custom RIFF chunk (`chunkId`) to a validated non-streaming
 * RIFF/WAVE buffer, updating the container RIFF size header. Rejects duplicate `chunkId`.
 *
 * @internal
 */
export function appendWavChunk(
  wavBytes: Uint8Array,
  chunkId: string,
  payload: Uint8Array,
): Uint8Array {
  assertValidCustomChunkId(chunkId, "appendWavChunk");
  if (!(payload instanceof Uint8Array)) {
    throw new F10Error("INVALID_VALUE", "appendWavChunk payload must be a Uint8Array");
  }
  const layout = parseWavLayout(wavBytes, false, chunkId);
  if (layout.chunk !== undefined) {
    throw new F10Error("INVALID_VALUE", `WAV already contains a "${chunkId}" chunk`);
  }

  const baseLen = layout.riffEnd;
  const basePad = baseLen % 2;
  const payloadLen = payload.byteLength;
  const payloadPad = payloadLen % 2;
  const totalBytes = baseLen + basePad + 8 + payloadLen + payloadPad;
  const newRiffSize = totalBytes - 8;
  if (newRiffSize > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "appendWavChunk result exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(totalBytes);
  out.set(wavBytes.subarray(0, baseLen), 0);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
  view.setUint32(4, newRiffSize, true);

  const chunkOffset = baseLen + basePad;
  writeFourCc(out, chunkOffset, chunkId);
  view.setUint32(chunkOffset + 4, payloadLen, true);
  out.set(payload, chunkOffset + 8);
  return out;
}

/**
 * Parses a RIFF/WAVE buffer (PCM16/24/32, IEEE float32, or `WAVE_FORMAT_EXTENSIBLE`) into
 * interleaved normalized `Float32Array` samples in `[-1, 1]`.
 */
export function parseWav(bytes: Uint8Array, options?: ParseWavOptions): WavAudio {
  const allowStreamingSentinel = parseAllowStreamingSentinel(options);
  const { header, dataOffset } = parseWavLayout(bytes, allowStreamingSentinel);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const totalSamples = header.frameCount * header.channels;
  const samples = new Float32Array(totalSamples);

  if (header.audioFormat === "pcm") {
    if (header.bitsPerSample === 16) {
      for (let i = 0; i < totalSamples; i += 1) {
        const v = view.getInt16(dataOffset + i * 2, true);
        samples[i] = v < 0 ? v / 32768 : v / 32767;
      }
    } else if (header.bitsPerSample === 24) {
      for (let i = 0; i < totalSamples; i += 1) {
        const pos = dataOffset + i * 3;
        const b0 = bytes[pos] ?? 0;
        const b1 = bytes[pos + 1] ?? 0;
        const b2 = bytes[pos + 2] ?? 0;
        let v = b0 | (b1 << 8) | (b2 << 16);
        if ((v & 0x80_0000) !== 0) {
          v |= ~0xff_ffff;
        }
        samples[i] = v < 0 ? v / 8_388_608 : v / 8_388_607;
      }
    } else {
      for (let i = 0; i < totalSamples; i += 1) {
        const v = view.getInt32(dataOffset + i * 4, true);
        samples[i] = v < 0 ? v / 2_147_483_648 : v / 2_147_483_647;
      }
    }
  } else {
    for (let i = 0; i < totalSamples; i += 1) {
      const v = view.getFloat32(dataOffset + i * 4, true);
      if (!Number.isFinite(v)) {
        throw new VideoError("INVALID_WAV", `WAV float32 sample at index ${i} is non-finite`);
      }
      samples[i] = v === 0 ? 0 : v;
    }
  }

  return {
    sampleRate: header.sampleRate,
    channels: header.channels,
    bitsPerSample: 16,
    frameCount: header.frameCount,
    durationSec: header.durationSec,
    samples,
  };
}

function writeCanonicalPcm16Header(
  out: Uint8Array,
  sampleRate: number,
  channels: 1 | 2,
  dataBytes: number,
): void {
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
  const blockAlign = channels * 2;
  const byteRate = sampleRate * blockAlign;
  writeFourCc(out, 0, "RIFF");
  view.setUint32(4, 36 + dataBytes, true);
  writeFourCc(out, 8, "WAVE");
  writeFourCc(out, 12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, WAVE_FORMAT_PCM, true);
  view.setUint16(22, channels, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, 16, true);
  writeFourCc(out, 36, "data");
  view.setUint32(40, dataBytes, true);
}

/**
 * Encodes interleaved `Float32Array` samples (`[-1, 1]`) into a canonical 44-byte RIFF/WAVE
 * PCM16 buffer with exact 0-LSB round-trip parity against `parseWav()`.
 */
export function encodeWavPcm16(
  samples: Float32Array,
  sampleRate: number,
  channels: 1 | 2,
): Uint8Array {
  if (!(samples instanceof Float32Array)) {
    throw new F10Error("INVALID_VALUE", "encodeWavPcm16 samples must be a Float32Array");
  }
  const validRate = assertValidSampleRate(sampleRate, "encodeWavPcm16");
  const validChannels = assertValidChannels(channels, "encodeWavPcm16");
  if (samples.length % validChannels !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `encodeWavPcm16 samples length (${samples.length}) must be divisible by channels (${validChannels})`,
    );
  }

  const dataBytes = samples.length * 2;
  if (36 + dataBytes > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "encodeWavPcm16 payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + dataBytes);
  writeCanonicalPcm16Header(out, validRate, validChannels, dataBytes);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);

  for (let i = 0; i < samples.length; i += 1) {
    const sample = samples[i] ?? 0;
    if (!Number.isFinite(sample)) {
      throw new F10Error(
        "INVALID_VALUE",
        `encodeWavPcm16 sample at index ${i} must be finite (got ${String(sample)})`,
      );
    }
    const clamped = sample < -1 ? -1 : sample > 1 ? 1 : sample;
    const int16 =
      clamped < 0
        ? Math.max(-32768, Math.round(clamped * 32768))
        : Math.min(32767, Math.round(clamped * 32767));
    view.setInt16(44 + i * 2, int16, true);
  }

  return out;
}

/**
 * Encodes interleaved `Float32Array` samples into a canonical 44-byte RIFF/WAVE IEEE float32
 * buffer (`audioFormat = 3`, `bitsPerSample = 32`) without clamping so unclipped float32 mixes
 * can feed directly into FFmpeg oversampled true-peak limiting.
 *
 * @internal
 */
export function encodeWavFloat32(
  samples: Float32Array,
  sampleRate: number,
  channels: 1 | 2,
): Uint8Array {
  if (!(samples instanceof Float32Array)) {
    throw new F10Error("INVALID_VALUE", "encodeWavFloat32 samples must be a Float32Array");
  }
  const validRate = assertValidSampleRate(sampleRate, "encodeWavFloat32");
  const validChannels = assertValidChannels(channels, "encodeWavFloat32");
  if (samples.length % validChannels !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `encodeWavFloat32 samples length (${samples.length}) must be divisible by channels (${validChannels})`,
    );
  }

  const dataBytes = samples.length * 4;
  if (36 + dataBytes > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "encodeWavFloat32 payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + dataBytes);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
  const blockAlign = validChannels * 4;
  const byteRate = validRate * blockAlign;
  writeFourCc(out, 0, "RIFF");
  view.setUint32(4, 36 + dataBytes, true);
  writeFourCc(out, 8, "WAVE");
  writeFourCc(out, 12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, WAVE_FORMAT_IEEE_FLOAT, true);
  view.setUint16(22, validChannels, true);
  view.setUint32(24, validRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, 32, true);
  writeFourCc(out, 36, "data");
  view.setUint32(40, dataBytes, true);

  for (let i = 0; i < samples.length; i += 1) {
    const sample = samples[i] ?? 0;
    if (!Number.isFinite(sample)) {
      throw new F10Error(
        "INVALID_VALUE",
        `encodeWavFloat32 sample at index ${i} must be finite (got ${String(sample)})`,
      );
    }
    view.setFloat32(44 + i * 4, sample === 0 ? 0 : sample, true);
  }

  return out;
}

/**
 * Wraps headerless little-endian signed 16-bit PCM bytes into a canonical 44-byte RIFF/WAVE buffer.
 */
export function wrapPcm16AsWav(
  pcmBytes: Uint8Array,
  sampleRate: number,
  channels: 1 | 2 = 1,
): Uint8Array {
  if (!(pcmBytes instanceof Uint8Array)) {
    throw new F10Error("INVALID_VALUE", "wrapPcm16AsWav pcmBytes must be a Uint8Array");
  }
  const validRate = assertValidSampleRate(sampleRate, "wrapPcm16AsWav");
  const validChannels = assertValidChannels(channels, "wrapPcm16AsWav");
  const blockAlign = validChannels * 2;
  if (pcmBytes.byteLength % blockAlign !== 0) {
    throw new VideoError(
      "INVALID_WAV",
      `raw PCM16 byte length (${pcmBytes.byteLength}) is not aligned to blockAlign (${blockAlign})`,
    );
  }
  if (36 + pcmBytes.byteLength > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "wrapPcm16AsWav payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + pcmBytes.byteLength);
  writeCanonicalPcm16Header(out, validRate, validChannels, pcmBytes.byteLength);
  out.set(pcmBytes, 44);
  return out;
}

/**
 * Generates an exact-length canonical 44-byte RIFF/WAVE PCM16 buffer of digital silence.
 */
export function createSilenceWavPcm16(
  frameCount: number,
  sampleRate: number,
  channels: 1 | 2,
): Uint8Array {
  if (typeof frameCount !== "number" || !Number.isSafeInteger(frameCount) || frameCount < 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `createSilenceWavPcm16 frameCount (${formatUnknownValue(frameCount)}) must be a non-negative integer`,
    );
  }
  const validRate = assertValidSampleRate(sampleRate, "createSilenceWavPcm16");
  const validChannels = assertValidChannels(channels, "createSilenceWavPcm16");
  const dataBytes = frameCount * validChannels * 2;
  if (36 + dataBytes > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "createSilenceWavPcm16 payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + dataBytes);
  writeCanonicalPcm16Header(out, validRate, validChannels, dataBytes);
  return out;
}

/**
 * Internal helper computing finite whole-clip RMS in dBFS (floored at `-120 dBFS` for silence).
 *
 * @internal
 */
export function measureClipRmsDbfs(samples: Float32Array): number {
  if (samples.length === 0) {
    return SILENCE_RMS_FLOOR_DBFS;
  }
  let sumSq = 0;
  for (let i = 0; i < samples.length; i += 1) {
    const s = samples[i] ?? 0;
    sumSq += s * s;
  }
  const rms = Math.sqrt(sumSq / samples.length);
  if (rms <= 0) {
    return SILENCE_RMS_FLOOR_DBFS;
  }
  return normalizeZero(Math.max(SILENCE_RMS_FLOOR_DBFS, 20 * Math.log10(rms)));
}

/**
 * Performs breath-preserving silence trimming, raised-cosine micro-fades, and capped fixed-target
 * active RMS leveling on a decoded `WavAudio` clip using canonical `DEFAULT_TRIM_OPTIONS`,
 * re-encoding the result as canonical PCM16 WAV.
 */
export function trimAndLevelWav(audio: WavAudio): TrimAndLevelResult {
  if (typeof audio !== "object" || audio === null) {
    throw new F10Error("INVALID_VALUE", "trimAndLevelWav audio must be a WavAudio object");
  }
  const sampleRate = assertValidSampleRate(audio.sampleRate, "trimAndLevelWav");
  const channels = assertValidChannels(audio.channels, "trimAndLevelWav");
  if (!(audio.samples instanceof Float32Array)) {
    throw new F10Error("INVALID_VALUE", "trimAndLevelWav audio.samples must be a Float32Array");
  }
  if (
    typeof audio.frameCount !== "number" ||
    !Number.isSafeInteger(audio.frameCount) ||
    audio.frameCount < 0 ||
    audio.samples.length !== audio.frameCount * channels
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "trimAndLevelWav audio.frameCount does not match audio.samples.length / channels",
    );
  }

  const profile = DEFAULT_TRIM_OPTIONS;
  const frameCount = audio.frameCount;
  const rawDurationSec = normalizeZero(frameCount / sampleRate);

  if (frameCount === 0) {
    const emptySamples = new Float32Array(0);
    const wavBytes = encodeWavPcm16(emptySamples, sampleRate, channels);
    return {
      audio: {
        sampleRate,
        channels,
        bitsPerSample: 16,
        frameCount: 0,
        durationSec: 0,
        samples: emptySamples,
      },
      wavBytes,
      rawDurationSec: 0,
      durationSec: 0,
      activeRmsDbfs: SILENCE_RMS_FLOOR_DBFS,
      appliedGainDb: 0,
      trimmedLeadSec: 0,
      trimmedTrailSec: 0,
    };
  }

  const winFrames = Math.max(1, Math.round((profile.windowMs / 1000) * sampleRate));
  const hopFrames = Math.max(1, Math.round((profile.hopMs / 1000) * sampleRate));

  let firstActiveFrame = frameCount;
  let lastActiveFrame = 0;
  let activeEnergySum = 0;
  let activeSampleCount = 0;
  let activeWinCount = 0;

  for (let start = 0; start < frameCount; start += hopFrames) {
    const end = Math.min(frameCount, start + winFrames);
    const sampleStart = start * channels;
    const sampleEnd = end * channels;
    let sumSq = 0;
    for (let i = sampleStart; i < sampleEnd; i += 1) {
      const s = audio.samples[i] ?? 0;
      if (!Number.isFinite(s)) {
        throw new F10Error(
          "INVALID_VALUE",
          `trimAndLevelWav sample at index ${i} must be finite (got ${String(s)})`,
        );
      }
      sumSq += s * s;
    }
    const count = sampleEnd - sampleStart;
    const rms = Math.sqrt(sumSq / count);
    const rmsDbfs =
      rms > 0 ? Math.max(SILENCE_RMS_FLOOR_DBFS, 20 * Math.log10(rms)) : SILENCE_RMS_FLOOR_DBFS;
    if (rmsDbfs >= profile.thresholdDbfs) {
      if (start < firstActiveFrame) {
        firstActiveFrame = start;
      }
      if (end > lastActiveFrame) {
        lastActiveFrame = end;
      }
      activeEnergySum += sumSq;
      activeSampleCount += count;
      activeWinCount += 1;
    }
  }

  if (activeWinCount === 0) {
    const preservedSamples = new Float32Array(audio.samples);
    const wavBytes = encodeWavPcm16(preservedSamples, sampleRate, channels);
    const wholeRmsDbfs = measureClipRmsDbfs(preservedSamples);
    return {
      audio: {
        sampleRate,
        channels,
        bitsPerSample: 16,
        frameCount,
        durationSec: rawDurationSec,
        samples: preservedSamples,
      },
      wavBytes,
      rawDurationSec,
      durationSec: rawDurationSec,
      activeRmsDbfs: wholeRmsDbfs,
      appliedGainDb: 0,
      trimmedLeadSec: 0,
      trimmedTrailSec: 0,
    };
  }

  const activeRms = Math.sqrt(activeEnergySum / activeSampleCount);
  const activeRmsDbfs =
    activeRms > 0
      ? normalizeZero(Math.max(SILENCE_RMS_FLOOR_DBFS, 20 * Math.log10(activeRms)))
      : SILENCE_RMS_FLOOR_DBFS;

  const padStartFrames = Math.round((profile.padStartMs / 1000) * sampleRate);
  const padEndFrames = Math.round((profile.padEndMs / 1000) * sampleRate);
  const trimStartFrame = Math.max(0, firstActiveFrame - padStartFrames);
  const trimEndFrame = Math.min(frameCount, lastActiveFrame + padEndFrames);
  const outFrames = trimEndFrame - trimStartFrame;

  const outSamples = new Float32Array(outFrames * channels);
  outSamples.set(audio.samples.subarray(trimStartFrame * channels, trimEndFrame * channels));

  let peak = 0;
  for (let i = 0; i < outSamples.length; i += 1) {
    const abs = Math.abs(outSamples[i] ?? 0);
    if (abs > peak) {
      peak = abs;
    }
  }

  let appliedGainDb = 0;
  if (activeRmsDbfs >= profile.minLevelRmsDbfs && peak > 0) {
    const rawDelta = profile.targetRmsDbfs - activeRmsDbfs;
    const desiredGainDb = Math.max(-profile.maxGainDb, Math.min(profile.maxGainDb, rawDelta));
    const peakDbfs = 20 * Math.log10(peak);
    const maxPeakGainDb = profile.peakCeilingDbfs - peakDbfs;
    appliedGainDb = normalizeZero(
      Math.max(-profile.maxGainDb, Math.min(desiredGainDb, maxPeakGainDb)),
    );
  }

  if (appliedGainDb !== 0) {
    const gainLin = 10 ** (appliedGainDb / 20);
    for (let i = 0; i < outSamples.length; i += 1) {
      const scaled = (outSamples[i] ?? 0) * gainLin;
      outSamples[i] = scaled < -1 ? -1 : scaled > 1 ? 1 : scaled;
    }
  }

  let fadeInN = Math.round((profile.fadeInMs / 1000) * sampleRate);
  let fadeOutN = Math.round((profile.fadeOutMs / 1000) * sampleRate);
  if (fadeInN + fadeOutN > outFrames) {
    const totalFade = fadeInN + fadeOutN;
    if (outFrames >= 2 && fadeInN > 0 && fadeOutN > 0) {
      fadeInN = Math.max(1, Math.min(outFrames - 1, Math.floor((fadeInN * outFrames) / totalFade)));
      fadeOutN = outFrames - fadeInN;
    } else {
      fadeInN = Math.floor((fadeInN * outFrames) / totalFade);
      fadeOutN = outFrames - fadeInN;
    }
  }

  for (let i = 0; i < fadeInN; i += 1) {
    const gain = 0.5 * (1 - Math.cos((Math.PI * i) / fadeInN));
    const base = i * channels;
    for (let ch = 0; ch < channels; ch += 1) {
      outSamples[base + ch] = normalizeZero((outSamples[base + ch] ?? 0) * gain);
    }
  }

  for (let k = 0; k < fadeOutN; k += 1) {
    const gain = 0.5 * (1 - Math.cos((Math.PI * k) / fadeOutN));
    const base = (outFrames - 1 - k) * channels;
    for (let ch = 0; ch < channels; ch += 1) {
      outSamples[base + ch] = normalizeZero((outSamples[base + ch] ?? 0) * gain);
    }
  }

  const wavBytes = encodeWavPcm16(outSamples, sampleRate, channels);
  const durationSec = normalizeZero(outFrames / sampleRate);
  const trimmedLeadSec = normalizeZero(trimStartFrame / sampleRate);
  const trimmedTrailSec = normalizeZero((frameCount - trimEndFrame) / sampleRate);

  return {
    audio: {
      sampleRate,
      channels,
      bitsPerSample: 16,
      frameCount: outFrames,
      durationSec,
      samples: outSamples,
    },
    wavBytes,
    rawDurationSec,
    durationSec,
    activeRmsDbfs,
    appliedGainDb,
    trimmedLeadSec,
    trimmedTrailSec,
  };
}
