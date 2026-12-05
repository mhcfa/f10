import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const BASE_FONT_PATH = resolve(REPO_ROOT, "crates/f10-fonts/fonts/IBMPlexMono-Regular.ttf");

export const DEFAULT_SYNTHETIC_CJK_FAMILY = "Test CJK";
export const DEFAULT_SYNTHETIC_CJK_CHARS = "中文测试收入亿元峰值目标年度季度基准情景乐观";

interface SfntTable {
  readonly tag: string;
  readonly tagBytes: Uint8Array;
  readonly data: Uint8Array;
}

function sfntChecksum(data: Uint8Array): number {
  let sum = 0;
  const fullWords = Math.floor(data.byteLength / 4) * 4;
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  for (let offset = 0; offset < fullWords; offset += 4) {
    sum = (sum + view.getUint32(offset, false)) >>> 0;
  }
  const remainder = data.byteLength - fullWords;
  if (remainder > 0) {
    const tail = new Uint8Array(4);
    tail.set(data.subarray(fullWords));
    const tailView = new DataView(tail.buffer);
    sum = (sum + tailView.getUint32(0, false)) >>> 0;
  }
  return sum >>> 0;
}

function asciiTagBytes(tag: string): Uint8Array {
  if (tag.length !== 4) {
    throw new Error(`SFNT tag must be 4 ASCII chars, got "${tag}"`);
  }
  return new Uint8Array([
    tag.charCodeAt(0),
    tag.charCodeAt(1),
    tag.charCodeAt(2),
    tag.charCodeAt(3),
  ]);
}

function readSfntTables(fontBytes: Uint8Array): {
  readonly version: Uint8Array;
  readonly tables: SfntTable[];
} {
  const view = new DataView(fontBytes.buffer, fontBytes.byteOffset, fontBytes.byteLength);
  const version = fontBytes.slice(0, 4);
  const numTables = view.getUint16(4, false);
  const tables: SfntTable[] = [];

  for (let idx = 0; idx < numTables; idx += 1) {
    const rec = 12 + idx * 16;
    const tagBytes = fontBytes.slice(rec, rec + 4);
    const tag = String.fromCharCode(
      tagBytes[0] ?? 0,
      tagBytes[1] ?? 0,
      tagBytes[2] ?? 0,
      tagBytes[3] ?? 0,
    );
    const offset = view.getUint32(rec + 8, false);
    const length = view.getUint32(rec + 12, false);
    tables.push({
      tag,
      tagBytes,
      data: fontBytes.slice(offset, offset + length),
    });
  }

  return { version, tables };
}

function buildUtf16NameTable(family: string, subfamily: string, postscript: string): Uint8Array {
  const full = `${family} ${subfamily}`;
  const entries: readonly (readonly [number, string])[] = [
    [1, family],
    [2, subfamily],
    [4, full],
    [6, postscript],
  ];

  const encodedChunks: Uint8Array[] = [];
  const records: {
    readonly nameId: number;
    readonly length: number;
    readonly offset: number;
  }[] = [];
  let storageByteLen = 0;

  for (const [nameId, value] of entries) {
    const encoded = new Uint8Array(value.length * 2);
    const view = new DataView(encoded.buffer);
    for (let i = 0; i < value.length; i += 1) {
      view.setUint16(i * 2, value.charCodeAt(i), false);
    }
    records.push({ nameId, length: encoded.byteLength, offset: storageByteLen });
    encodedChunks.push(encoded);
    storageByteLen += encoded.byteLength;
  }

  const storageOffset = 6 + records.length * 12;
  const out = new Uint8Array(storageOffset + storageByteLen);
  const view = new DataView(out.buffer);
  view.setUint16(0, 0, false);
  view.setUint16(2, records.length, false);
  view.setUint16(4, storageOffset, false);

  for (let i = 0; i < records.length; i += 1) {
    const rec = records[i];
    if (rec === undefined) continue;
    const base = 6 + i * 12;
    view.setUint16(base, 3, false);
    view.setUint16(base + 2, 1, false);
    view.setUint16(base + 4, 0x0409, false);
    view.setUint16(base + 6, rec.nameId, false);
    view.setUint16(base + 8, rec.length, false);
    view.setUint16(base + 10, rec.offset, false);
  }

  let cursor = storageOffset;
  for (const chunk of encodedChunks) {
    out.set(chunk, cursor);
    cursor += chunk.byteLength;
  }
  return out;
}

function buildFormat4Cmap(mappings: readonly (readonly [number, number])[]): Uint8Array {
  const segments: (readonly [number, number])[] = mappings.toSorted((a, b) => a[0] - b[0]);
  segments.push([0xffff, 0]);

  const segCount = segments.length;
  const segCountX2 = segCount * 2;
  const entrySelector = Math.floor(Math.log2(segCount));
  const searchRange = (1 << entrySelector) * 2;
  const rangeShift = segCountX2 - searchRange;

  const subtableLen = 16 + segCount * 8;
  const out = new Uint8Array(12 + subtableLen);
  const view = new DataView(out.buffer);

  // cmap header + 1 platform-3 encoding-1 record
  view.setUint16(0, 0, false);
  view.setUint16(2, 1, false);
  view.setUint16(4, 3, false);
  view.setUint16(6, 1, false);
  view.setUint32(8, 12, false);

  // format-4 subtable header
  let cursor = 12;
  view.setUint16(cursor, 4, false);
  view.setUint16(cursor + 2, subtableLen, false);
  view.setUint16(cursor + 4, 0, false);
  view.setUint16(cursor + 6, segCountX2, false);
  view.setUint16(cursor + 8, searchRange, false);
  view.setUint16(cursor + 10, entrySelector, false);
  view.setUint16(cursor + 12, rangeShift, false);
  cursor += 14;

  // endCode[]
  for (const [cp] of segments) {
    view.setUint16(cursor, cp, false);
    cursor += 2;
  }
  // reservedPad
  view.setUint16(cursor, 0, false);
  cursor += 2;
  // startCode[]
  for (const [cp] of segments) {
    view.setUint16(cursor, cp, false);
    cursor += 2;
  }
  // idDelta[]
  for (const [cp, gid] of segments) {
    const delta = cp === 0xffff ? 1 : (gid - cp) & 0xffff;
    view.setUint16(cursor, delta, false);
    cursor += 2;
  }
  // idRangeOffset[] (zeros)
  for (let i = 0; i < segCount; i += 1) {
    view.setUint16(cursor, 0, false);
    cursor += 2;
  }

  return out;
}

function buildSfnt(version: Uint8Array, inputTables: readonly SfntTable[]): Uint8Array {
  const tables = inputTables.toSorted((a, b) => (a.tag < b.tag ? -1 : a.tag > b.tag ? 1 : 0));
  const numTables = tables.length;
  const entrySelector = Math.floor(Math.log2(numTables));
  const searchRange = (1 << entrySelector) * 16;
  const rangeShift = numTables * 16 - searchRange;

  const headerAndDirLen = 12 + numTables * 16;
  let totalLen = headerAndDirLen;
  for (const table of tables) {
    totalLen = Math.ceil(totalLen / 4) * 4;
    totalLen += table.data.byteLength;
  }

  const out = new Uint8Array(totalLen);
  const view = new DataView(out.buffer);
  out.set(version, 0);
  view.setUint16(4, numTables, false);
  view.setUint16(6, searchRange, false);
  view.setUint16(8, entrySelector, false);
  view.setUint16(10, rangeShift, false);

  let cursor = headerAndDirLen;
  let headOffset: number | undefined;

  for (let idx = 0; idx < tables.length; idx += 1) {
    const table = tables[idx];
    if (table === undefined) continue;
    cursor = Math.ceil(cursor / 4) * 4;

    const body = table.data.slice();
    if (table.tag === "head" && body.byteLength >= 12) {
      body.fill(0, 8, 12);
      headOffset = cursor;
    }

    const checksum = sfntChecksum(body);
    out.set(body, cursor);

    const rec = 12 + idx * 16;
    out.set(table.tagBytes, rec);
    view.setUint32(rec + 4, checksum, false);
    view.setUint32(rec + 8, cursor, false);
    view.setUint32(rec + 12, body.byteLength, false);

    cursor += body.byteLength;
  }

  if (headOffset !== undefined) {
    const adjustment = (0xb1b0afba - sfntChecksum(out)) >>> 0;
    view.setUint32(headOffset + 8, adjustment, false);
  }

  return out;
}

/**
 * Builds a deterministic, hermetic in-memory TrueType `.ttf` mapping the requested BMP CJK
 * codepoints to valid non-zero glyphs from bundled `IBMPlexMono-Regular.ttf`, mirroring
 * `crates/f10-core/tests/common/font_fixtures.rs` with zero host OS font discovery.
 */
export function buildSyntheticCjkFont(options?: {
  readonly family?: string;
  readonly postscript?: string;
  readonly chars?: string;
}): Uint8Array {
  const family = options?.family ?? DEFAULT_SYNTHETIC_CJK_FAMILY;
  const postscript = options?.postscript ?? "TestCJK-Regular";
  const chars = options?.chars ?? DEFAULT_SYNTHETIC_CJK_CHARS;

  const uniqueCodepoints = Array.from(new Set(Array.from(chars, (ch) => ch.codePointAt(0) ?? 0)))
    .filter((cp) => cp > 0 && cp < 0xffff)
    .toSorted((a, b) => a - b);

  const mappings: readonly (readonly [number, number])[] = uniqueCodepoints.map((cp, idx) => [
    cp,
    4 + idx,
  ]);

  const baseBytes = new Uint8Array(readFileSync(BASE_FONT_PATH));
  const { version, tables } = readSfntTables(baseBytes);
  const filtered = tables.filter((t) => t.tag !== "name" && t.tag !== "cmap");
  filtered.push(
    {
      tag: "name",
      tagBytes: asciiTagBytes("name"),
      data: buildUtf16NameTable(family, "Regular", postscript),
    },
    {
      tag: "cmap",
      tagBytes: asciiTagBytes("cmap"),
      data: buildFormat4Cmap(mappings),
    },
  );
  return buildSfnt(version, filtered);
}
