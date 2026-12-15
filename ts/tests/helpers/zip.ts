import { crc32, inflateRawSync } from "node:zlib";

const LOCAL_FILE_HEADER_SIG = 0x0403_4b50;
const CENTRAL_DIR_HEADER_SIG = 0x0201_4b50;
const END_OF_CENTRAL_DIR_SIG = 0x0605_4b50;
const EOCD_MIN_LEN = 22;
const MAX_ZIP_COMMENT_LEN = 0xffff;

const UTF8_DECODER = new TextDecoder("utf-8", { fatal: true });

export interface ZipEntry {
  readonly name: string;
  readonly flags: number;
  readonly method: number;
  readonly crc32: number;
  readonly compressedSize: number;
  readonly uncompressedSize: number;
  readonly data: Uint8Array;
}

export interface ParsedZip {
  readonly entries: ReadonlyMap<string, ZipEntry>;
  entryNames(): readonly string[];
  readBytes(name: string): Uint8Array;
  readText(name: string): string;
}

function findEocdOffset(view: DataView, byteLength: number): number {
  if (byteLength < EOCD_MIN_LEN) {
    throw new Error(`invalid ZIP: shorter than ${EOCD_MIN_LEN} bytes (${byteLength})`);
  }
  const minOffset = Math.max(0, byteLength - EOCD_MIN_LEN - MAX_ZIP_COMMENT_LEN);
  for (let offset = byteLength - EOCD_MIN_LEN; offset >= minOffset; offset -= 1) {
    if (view.getUint32(offset, true) === END_OF_CENTRAL_DIR_SIG) {
      const commentLen = view.getUint16(offset + 20, true);
      if (offset + EOCD_MIN_LEN + commentLen === byteLength) {
        return offset;
      }
    }
  }
  throw new Error("invalid ZIP: missing End of Central Directory record");
}

/**
 * Parses a ZIP / OOXML (`.pptx`) buffer via its central directory, validating local headers,
 * uncompressed lengths, and CRC-32 checksums, and decompressing `Store` / `Deflate` payloads.
 */
export function parseZip(bytes: Uint8Array): ParsedZip {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const eocdOffset = findEocdOffset(view, bytes.byteLength);

  const diskNumber = view.getUint16(eocdOffset + 4, true);
  const cdDisk = view.getUint16(eocdOffset + 6, true);
  const diskEntries = view.getUint16(eocdOffset + 8, true);
  const totalEntries = view.getUint16(eocdOffset + 10, true);
  const cdSize = view.getUint32(eocdOffset + 12, true);
  const cdOffset = view.getUint32(eocdOffset + 16, true);

  if (diskNumber !== 0 || cdDisk !== 0 || diskEntries !== totalEntries) {
    throw new Error("invalid ZIP: multi-disk archives are unsupported");
  }
  if (cdOffset + cdSize > eocdOffset) {
    throw new Error("invalid ZIP: central directory exceeds EOCD offset");
  }

  const entries = new Map<string, ZipEntry>();
  let cursor = cdOffset;

  for (let idx = 0; idx < totalEntries; idx += 1) {
    if (cursor + 46 > cdOffset + cdSize) {
      throw new Error(`invalid ZIP: truncated central directory entry ${idx}`);
    }
    const sig = view.getUint32(cursor, true);
    if (sig !== CENTRAL_DIR_HEADER_SIG) {
      throw new Error(`invalid ZIP: bad central directory signature at offset ${cursor}`);
    }

    const flags = view.getUint16(cursor + 8, true);
    const method = view.getUint16(cursor + 10, true);
    const expectedCrc = view.getUint32(cursor + 16, true);
    const compressedSize = view.getUint32(cursor + 20, true);
    const uncompressedSize = view.getUint32(cursor + 24, true);
    const nameLen = view.getUint16(cursor + 28, true);
    const extraLen = view.getUint16(cursor + 30, true);
    const commentLen = view.getUint16(cursor + 32, true);
    const localHeaderOffset = view.getUint32(cursor + 42, true);

    const nameStart = cursor + 46;
    const nameEnd = nameStart + nameLen;
    const nextCursor = nameEnd + extraLen + commentLen;
    if (nextCursor > cdOffset + cdSize) {
      throw new Error(`invalid ZIP: central directory metadata exceeds bounds at entry ${idx}`);
    }

    const name = UTF8_DECODER.decode(bytes.subarray(nameStart, nameEnd));
    if (entries.has(name)) {
      throw new Error(`invalid ZIP: duplicate entry "${name}"`);
    }

    if (localHeaderOffset + 30 > cdOffset) {
      throw new Error(`invalid ZIP: local header for "${name}" out of bounds`);
    }
    const localSig = view.getUint32(localHeaderOffset, true);
    if (localSig !== LOCAL_FILE_HEADER_SIG) {
      throw new Error(`invalid ZIP: bad local header signature for "${name}"`);
    }
    const localMethod = view.getUint16(localHeaderOffset + 8, true);
    if (localMethod !== method) {
      throw new Error(
        `invalid ZIP: local/central compression method mismatch for "${name}" (${localMethod} vs ${method})`,
      );
    }
    const localNameLen = view.getUint16(localHeaderOffset + 26, true);
    const localExtraLen = view.getUint16(localHeaderOffset + 28, true);
    const payloadStart = localHeaderOffset + 30 + localNameLen + localExtraLen;
    const payloadEnd = payloadStart + compressedSize;
    if (payloadEnd > cdOffset) {
      throw new Error(`invalid ZIP: payload for "${name}" exceeds central directory start`);
    }

    const compressed = bytes.subarray(payloadStart, payloadEnd);
    let data: Uint8Array;
    if (method === 0) {
      data = new Uint8Array(compressed);
    } else if (method === 8) {
      const inflated = inflateRawSync(compressed);
      data = new Uint8Array(inflated.buffer, inflated.byteOffset, inflated.byteLength);
    } else {
      throw new Error(`invalid ZIP: unsupported compression method ${method} for "${name}"`);
    }

    if (data.byteLength !== uncompressedSize) {
      throw new Error(
        `invalid ZIP: uncompressed size mismatch for "${name}" (expected ${uncompressedSize}, got ${data.byteLength})`,
      );
    }
    const actualCrc = crc32(data);
    if (actualCrc !== expectedCrc) {
      throw new Error(
        `invalid ZIP: CRC-32 mismatch for "${name}" (expected 0x${expectedCrc.toString(16)}, got 0x${actualCrc.toString(16)})`,
      );
    }

    entries.set(name, {
      name,
      flags,
      method,
      crc32: expectedCrc,
      compressedSize,
      uncompressedSize,
      data,
    });
    cursor = nextCursor;
  }

  if (cursor !== cdOffset + cdSize) {
    throw new Error("invalid ZIP: central directory trailing bytes");
  }

  return {
    entries,
    entryNames(): readonly string[] {
      return [...entries.keys()];
    },
    readBytes(name: string): Uint8Array {
      const entry = entries.get(name);
      if (entry === undefined) {
        throw new Error(`missing ZIP entry "${name}"`);
      }
      return entry.data;
    },
    readText(name: string): string {
      return UTF8_DECODER.decode(this.readBytes(name));
    },
  };
}
