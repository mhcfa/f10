/**
 * Pure-TypeScript RIFF/WAVE parser (`parseWav`, `parseWavHeader`), canonical 44-byte IEEE
 * float32 WAV encoder (`encodeWavFloat32`), and exact-length PCM16 silence generator
 * (`createSilenceWavPcm16`).
 */

import { F10Error, formatUnknownValue } from "../../errors.js";
import { normalizeZero } from "../../video/easing.js";
import { VideoError } from "./errors.js";

export const MIN_SAMPLE_RATE = 8_000;
export const MAX_SAMPLE_RATE = 192_000;
const MAX_RIFF_SIZE = 0xffff_ffff;

const WAVE_FORMAT_PCM = 1;
const WAVE_FORMAT_IEEE_FLOAT = 3;
const WAVE_FORMAT_EXTENSIBLE = 0xfffe;

const SUBFORMAT_GUID_PCM = new Uint8Array([
  0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
]);
const SUBFORMAT_GUID_IEEE_FLOAT = new Uint8Array([
  0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
]);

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
  readonly frameCount: number;
  readonly durationSec: number;
  readonly samples: Float32Array;
}

interface ParsedWavLayout {
  readonly header: WavHeaderInfo;
  readonly dataOffset: number;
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

export function assertValidSampleRate(sampleRate: unknown, label: string): number {
  if (
    typeof sampleRate !== "number" ||
    !Number.isSafeInteger(sampleRate) ||
    sampleRate < MIN_SAMPLE_RATE ||
    sampleRate > MAX_SAMPLE_RATE
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} (${formatUnknownValue(sampleRate)}) must be an integer in [${MIN_SAMPLE_RATE}, ${MAX_SAMPLE_RATE}]`,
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

function parseWavLayout(bytes: Uint8Array): ParsedWavLayout {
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
  if (riffSize < 4) {
    throw new VideoError("INVALID_WAV", `invalid RIFF chunk size (${riffSize})`);
  }
  const riffEnd = 8 + riffSize;
  if (riffEnd > bytes.byteLength) {
    throw new VideoError(
      "INVALID_WAV",
      `truncated RIFF payload: declared ${riffEnd} bytes, got ${bytes.byteLength}`,
    );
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

    if (chunkDataStart + chunkSize > riffEnd) {
      throw new VideoError(
        "INVALID_WAV",
        `truncated "${chunkId}" chunk at offset ${offset}: declared ${chunkSize} bytes, ${riffEnd - chunkDataStart} available`,
      );
    }
    const nextOffset =
      chunkSize % 2 === 1
        ? chunkDataStart + chunkSize === riffEnd
          ? riffEnd
          : chunkDataStart + chunkSize + 1
        : chunkDataStart + chunkSize;

    if (chunkId === "fmt ") {
      if (hasFmt) {
        throw new VideoError("INVALID_WAV", 'duplicate "fmt " chunk in WAV');
      }
      if (chunkSize < 16) {
        throw new VideoError("INVALID_WAV", `invalid "fmt " chunk size (${chunkSize} < 16)`);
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
        if (chunkSize < 40) {
          throw new VideoError(
            "INVALID_WAV",
            `WAVE_FORMAT_EXTENSIBLE "fmt " chunk too short (${chunkSize} < 40)`,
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
      dataBytes = chunkSize;
      hasData = true;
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
  };
}

/**
 * Parses and strictly validates RIFF/WAVE header metadata without decoding sample frames.
 */
export function parseWavHeader(bytes: Uint8Array): WavHeaderInfo {
  return parseWavLayout(bytes).header;
}

/**
 * Parses a RIFF/WAVE buffer (PCM16/24/32, IEEE float32, or `WAVE_FORMAT_EXTENSIBLE`) into
 * interleaved normalized `Float32Array` samples in `[-1, 1]`.
 */
export function parseWav(bytes: Uint8Array): WavAudio {
  const { header, dataOffset } = parseWavLayout(bytes);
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
    frameCount: header.frameCount,
    durationSec: header.durationSec,
    samples,
  };
}

/**
 * Encodes interleaved `Float32Array` samples into a canonical 44-byte RIFF/WAVE IEEE float32
 * buffer (`audioFormat = 3`, `bitsPerSample = 32`) without clamping so unclipped float32 mixes
 * and high-bit-depth voice stems feed directly into FFmpeg mastering without PCM16 quantization.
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
  const validRate = assertValidSampleRate(sampleRate, "encodeWavFloat32 sampleRate");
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
  const validRate = assertValidSampleRate(sampleRate, "createSilenceWavPcm16 sampleRate");
  const validChannels = assertValidChannels(channels, "createSilenceWavPcm16");
  const dataBytes = frameCount * validChannels * 2;
  if (36 + dataBytes > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "createSilenceWavPcm16 payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + dataBytes);
  const view = new DataView(out.buffer, out.byteOffset, out.byteLength);
  const blockAlign = validChannels * 2;
  const byteRate = validRate * blockAlign;
  writeFourCc(out, 0, "RIFF");
  view.setUint32(4, 36 + dataBytes, true);
  writeFourCc(out, 8, "WAVE");
  writeFourCc(out, 12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, WAVE_FORMAT_PCM, true);
  view.setUint16(22, validChannels, true);
  view.setUint32(24, validRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, 16, true);
  writeFourCc(out, 36, "data");
  view.setUint32(40, dataBytes, true);
  return out;
}
