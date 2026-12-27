/**
 * Test-only WAV PCM16 fixture encoder extracted from production `ts/src/node/video/wav.ts`.
 */

import { F10Error, formatUnknownValue } from "../../src/errors.js";

const MIN_SAMPLE_RATE = 8_000;
const MAX_SAMPLE_RATE = 192_000;
const MAX_RIFF_SIZE = 0xffff_ffff;
const WAVE_FORMAT_PCM = 1;

function writeFourCc(bytes: Uint8Array, offset: number, fourCc: string): void {
  bytes[offset] = fourCc.charCodeAt(0);
  bytes[offset + 1] = fourCc.charCodeAt(1);
  bytes[offset + 2] = fourCc.charCodeAt(2);
  bytes[offset + 3] = fourCc.charCodeAt(3);
}

/**
 * Encodes interleaved `Float32Array` samples (`[-1, 1]`) into a canonical 44-byte RIFF/WAVE
 * PCM16 buffer for test fixtures.
 */
export function encodeWavPcm16(
  samples: Float32Array,
  sampleRate: number,
  channels: 1 | 2,
): Uint8Array {
  if (!(samples instanceof Float32Array)) {
    throw new F10Error("INVALID_VALUE", "encodeWavPcm16 samples must be a Float32Array");
  }
  if (
    typeof sampleRate !== "number" ||
    !Number.isSafeInteger(sampleRate) ||
    sampleRate < MIN_SAMPLE_RATE ||
    sampleRate > MAX_SAMPLE_RATE
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `encodeWavPcm16 sampleRate (${formatUnknownValue(sampleRate)}) must be an integer in [${MIN_SAMPLE_RATE}, ${MAX_SAMPLE_RATE}]`,
    );
  }
  if (channels !== 1 && channels !== 2) {
    throw new F10Error(
      "INVALID_VALUE",
      `encodeWavPcm16 channels (${formatUnknownValue(channels)}) must be 1 or 2`,
    );
  }
  if (samples.length % channels !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `encodeWavPcm16 samples length (${samples.length}) must be divisible by channels (${channels})`,
    );
  }

  const dataBytes = samples.length * 2;
  if (36 + dataBytes > MAX_RIFF_SIZE) {
    throw new F10Error("INVALID_VALUE", "encodeWavPcm16 payload exceeds 4 GiB RIFF limit");
  }

  const out = new Uint8Array(44 + dataBytes);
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
