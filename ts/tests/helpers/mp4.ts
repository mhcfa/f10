import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";

export interface Mp4TopLevelBox {
  readonly type: string;
  readonly offset: number;
  readonly size: number;
}

/**
 * Pure-JS ISO BMFF / MP4 top-level box walker supporting standard 32-bit sizes, 64-bit
 * `largesize` boxes (`size === 1`), and open-ended EOF boxes (`size === 0`).
 */
export function parseMp4TopLevelBoxes(bytes: Uint8Array): readonly Mp4TopLevelBox[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const boxes: Mp4TopLevelBox[] = [];
  let offset = 0;

  while (offset + 8 <= bytes.byteLength) {
    const rawSize = view.getUint32(offset, false);
    const type = String.fromCharCode(
      bytes[offset + 4] ?? 0,
      bytes[offset + 5] ?? 0,
      bytes[offset + 6] ?? 0,
      bytes[offset + 7] ?? 0,
    );

    let size: number;
    if (rawSize === 0) {
      size = bytes.byteLength - offset;
    } else if (rawSize === 1) {
      if (offset + 16 > bytes.byteLength) {
        throw new Error(`truncated 64-bit MP4 box "${type}" at offset ${offset}`);
      }
      const hi = view.getUint32(offset + 8, false);
      const lo = view.getUint32(offset + 12, false);
      size = hi * 0x1_0000_0000 + lo;
    } else {
      size = rawSize;
    }

    if (size < 8 || offset + size > bytes.byteLength) {
      throw new Error(
        `invalid MP4 box "${type}" at offset ${offset}: size=${size}, fileLength=${bytes.byteLength}`,
      );
    }

    boxes.push({ type, offset, size });
    offset += size;
  }

  if (offset !== bytes.byteLength) {
    throw new Error(`trailing ${bytes.byteLength - offset} unparsed bytes at end of MP4`);
  }

  return boxes;
}

export function assertFaststartMoovBeforeMdat(mp4Path: string): readonly Mp4TopLevelBox[] {
  const buf = readFileSync(mp4Path);
  const bytes = new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
  const boxes = parseMp4TopLevelBoxes(bytes);
  const moov = boxes.find((b) => b.type === "moov");
  const mdat = boxes.find((b) => b.type === "mdat");
  if (moov === undefined) {
    throw new Error(`MP4 "${mp4Path}" is missing a top-level "moov" atom`);
  }
  if (mdat === undefined) {
    throw new Error(`MP4 "${mp4Path}" is missing a top-level "mdat" atom`);
  }
  if (moov.offset >= mdat.offset) {
    throw new Error(
      `MP4 "${mp4Path}" is not +faststart: moov (${moov.offset}) must precede mdat (${mdat.offset})`,
    );
  }
  return boxes;
}

export interface FfprobeVideoStream {
  readonly codecName: string;
  readonly pixFmt: string;
  readonly width: number;
  readonly height: number;
  readonly rFrameRate: string;
  readonly avgFrameRate: string;
  readonly nbReadFrames: number;
  readonly colorPrimaries?: string;
  readonly colorTransfer?: string;
  readonly colorSpace?: string;
  readonly colorRange?: string;
  readonly profile?: string;
  readonly durationSec?: number;
}

export interface FfprobeAudioStream {
  readonly codecName: string;
  readonly sampleRate: number;
  readonly channels: number;
  readonly durationSec?: number;
}

export interface FfprobeMp4Report {
  readonly formatName: string;
  readonly durationSec: number;
  readonly video: FfprobeVideoStream;
  readonly audio: FfprobeAudioStream;
}

function isObjectRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function getOptionalString(obj: Record<string, unknown>, key: string): string | undefined {
  const val = obj[key];
  return typeof val === "string" ? val : undefined;
}

function getRequiredString(obj: Record<string, unknown>, key: string, ctx: string): string {
  const val = obj[key];
  if (typeof val !== "string") {
    throw new Error(`ffprobe ${ctx}.${key} must be a string`);
  }
  return val;
}

function getRequiredNumber(obj: Record<string, unknown>, key: string, ctx: string): number {
  const val = obj[key];
  const num = typeof val === "number" ? val : typeof val === "string" ? Number(val) : Number.NaN;
  if (!Number.isFinite(num)) {
    throw new Error(`ffprobe ${ctx}.${key} must be a finite number (got ${String(val)})`);
  }
  return num;
}

function getOptionalNumber(obj: Record<string, unknown>, key: string): number | undefined {
  const val = obj[key];
  if (val === undefined) {
    return undefined;
  }
  const num = typeof val === "number" ? val : typeof val === "string" ? Number(val) : Number.NaN;
  return Number.isFinite(num) ? num : undefined;
}

export async function probeMp4(mp4Path: string): Promise<FfprobeMp4Report> {
  const { stdout, stderr, exitCode } = await new Promise<{
    readonly stdout: string;
    readonly stderr: string;
    readonly exitCode: number;
  }>((resolveRun, rejectRun) => {
    const child = spawn(
      "ffprobe",
      ["-v", "error", "-count_frames", "-show_format", "-show_streams", "-of", "json", mp4Path],
      { stdio: ["ignore", "pipe", "pipe"] },
    );
    let out = "";
    let err = "";
    child.stdout.setEncoding("utf8");
    child.stderr.setEncoding("utf8");
    child.stdout.on("data", (chunk: string) => {
      out += chunk;
    });
    child.stderr.on("data", (chunk: string) => {
      err += chunk;
    });
    child.once("error", rejectRun);
    child.once("close", (code) => {
      resolveRun({ stdout: out, stderr: err, exitCode: code ?? -1 });
    });
  });

  if (exitCode !== 0) {
    throw new Error(`ffprobe failed with exit code ${exitCode}: ${stderr.trim()}`);
  }

  const parsed: unknown = JSON.parse(stdout);
  if (!isObjectRecord(parsed)) {
    throw new Error("ffprobe output must be a JSON object");
  }
  const rawFormat = parsed.format;
  const rawStreams = parsed.streams;
  if (!isObjectRecord(rawFormat) || !Array.isArray(rawStreams)) {
    throw new Error("ffprobe output missing format or streams");
  }

  let videoStream: FfprobeVideoStream | undefined;
  let audioStream: FfprobeAudioStream | undefined;

  for (const rawStream of rawStreams) {
    if (!isObjectRecord(rawStream)) {
      continue;
    }
    const codecType = getOptionalString(rawStream, "codec_type");
    if (codecType === "video" && videoStream === undefined) {
      const colorPrimaries = getOptionalString(rawStream, "color_primaries");
      const colorTransfer = getOptionalString(rawStream, "color_transfer");
      const colorSpace = getOptionalString(rawStream, "color_space");
      const colorRange = getOptionalString(rawStream, "color_range");
      const profile = getOptionalString(rawStream, "profile");
      const durationSec = getOptionalNumber(rawStream, "duration");
      videoStream = {
        codecName: getRequiredString(rawStream, "codec_name", "video"),
        pixFmt: getRequiredString(rawStream, "pix_fmt", "video"),
        width: getRequiredNumber(rawStream, "width", "video"),
        height: getRequiredNumber(rawStream, "height", "video"),
        rFrameRate: getRequiredString(rawStream, "r_frame_rate", "video"),
        avgFrameRate: getRequiredString(rawStream, "avg_frame_rate", "video"),
        nbReadFrames: getRequiredNumber(rawStream, "nb_read_frames", "video"),
        ...(colorPrimaries !== undefined ? { colorPrimaries } : {}),
        ...(colorTransfer !== undefined ? { colorTransfer } : {}),
        ...(colorSpace !== undefined ? { colorSpace } : {}),
        ...(colorRange !== undefined ? { colorRange } : {}),
        ...(profile !== undefined ? { profile } : {}),
        ...(durationSec !== undefined ? { durationSec } : {}),
      };
    } else if (codecType === "audio" && audioStream === undefined) {
      const durationSec = getOptionalNumber(rawStream, "duration");
      audioStream = {
        codecName: getRequiredString(rawStream, "codec_name", "audio"),
        sampleRate: getRequiredNumber(rawStream, "sample_rate", "audio"),
        channels: getRequiredNumber(rawStream, "channels", "audio"),
        ...(durationSec !== undefined ? { durationSec } : {}),
      };
    }
  }

  if (videoStream === undefined) {
    throw new Error(`ffprobe found no video stream in "${mp4Path}"`);
  }
  if (audioStream === undefined) {
    throw new Error(`ffprobe found no audio stream in "${mp4Path}"`);
  }

  return {
    formatName: getRequiredString(rawFormat, "format_name", "format"),
    durationSec: getRequiredNumber(rawFormat, "duration", "format"),
    video: videoStream,
    audio: audioStream,
  };
}
