import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const BASE_FONT_PATH = resolve(REPO_ROOT, "crates/f10-fonts/fonts/InstrumentSans-Regular.ttf");

export const DEFAULT_SYNTHETIC_VARIABLE_FAMILY = "Test Variable Sans";

export interface SyntheticVariableAxis {
  readonly tag: string;
  readonly min: number;
  readonly default: number;
  readonly max: number;
}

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

function buildFvarTable(axes: readonly SyntheticVariableAxis[]): Uint8Array {
  const out = new Uint8Array(16 + axes.length * 20);
  const view = new DataView(out.buffer);
  view.setUint16(0, 1, false); // majorVersion
  view.setUint16(2, 0, false); // minorVersion
  view.setUint16(4, 16, false); // axesArrayOffset
  view.setUint16(6, 2, false); // reserved
  view.setUint16(8, axes.length, false); // axisCount
  view.setUint16(10, 20, false); // axisSize
  view.setUint16(12, 0, false); // instanceCount
  view.setUint16(14, axes.length * 4 + 4, false); // instanceSize

  for (let i = 0; i < axes.length; i += 1) {
    const axis = axes[i];
    if (axis === undefined) continue;
    const base = 16 + i * 20;
    out.set(asciiTagBytes(axis.tag), base);
    view.setInt32(base + 4, Math.round(axis.min * 65536), false);
    view.setInt32(base + 8, Math.round(axis.default * 65536), false);
    view.setInt32(base + 12, Math.round(axis.max * 65536), false);
    view.setUint16(base + 16, 0, false); // flags
    view.setUint16(base + 18, 256, false); // axisNameID
  }
  return out;
}

function buildUniformWghtHvar(
  axisCount: number,
  wghtAxisIdx: number,
  advanceDelta: number,
): Uint8Array {
  const regionListLen = 4 + axisCount * 6;
  const varDataLen = 10; // itemCount(2) + wordDeltaCount(2) + regionIndexCount(2) + regionIdx(2) + i16 delta(2)
  const ivsLen = 12 + regionListLen + varDataLen;
  const mapLen = 5; // format(2) + mapCount(2) + 1-byte entry(1)
  const out = new Uint8Array(20 + ivsLen + mapLen);
  const view = new DataView(out.buffer);

  // HVAR header
  view.setUint16(0, 1, false);
  view.setUint16(2, 0, false);
  view.setUint32(4, 20, false); // itemVariationStoreOffset
  view.setUint32(8, 20 + ivsLen, false); // advanceWidthMappingOffset
  view.setUint32(12, 0, false);
  view.setUint32(16, 0, false);

  // ItemVariationStore at offset 20
  const ivsBase = 20;
  view.setUint16(ivsBase, 1, false); // format
  view.setUint32(ivsBase + 2, 12, false); // variationRegionListOffset
  view.setUint16(ivsBase + 6, 1, false); // itemVariationDataCount
  view.setUint32(ivsBase + 8, 12 + regionListLen, false); // itemVariationDataOffsets[0]

  // VariationRegionList
  const rlBase = ivsBase + 12;
  view.setUint16(rlBase, axisCount, false);
  view.setUint16(rlBase + 2, 1, false); // regionCount = 1
  for (let a = 0; a < axisCount; a += 1) {
    const rec = rlBase + 4 + a * 6;
    if (a === wghtAxisIdx) {
      view.setInt16(rec, 0, false);
      view.setInt16(rec + 2, 0x4000, false);
      view.setInt16(rec + 4, 0x4000, false);
    } else {
      view.setInt16(rec, 0, false);
      view.setInt16(rec + 2, 0, false);
      view.setInt16(rec + 4, 0, false);
    }
  }

  // ItemVariationData
  const vdBase = rlBase + regionListLen;
  view.setUint16(vdBase, 1, false); // itemCount
  view.setUint16(vdBase + 2, 1, false); // wordDeltaCount
  view.setUint16(vdBase + 4, 1, false); // regionIndexCount
  view.setUint16(vdBase + 6, 0, false); // regionIndexes[0] = 0
  view.setInt16(vdBase + 8, advanceDelta, false);

  // Format 0 DeltaSetIndexMap mapping all glyphs to (outer=0, inner=0)
  const mapBase = ivsBase + ivsLen;
  view.setUint16(mapBase, 0, false);
  view.setUint16(mapBase + 2, 1, false);
  view.setUint8(mapBase + 4, 0);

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
 * Builds a deterministic, hermetic in-memory TrueType variable font (`fvar` + `HVAR`)
 * from bundled `InstrumentSans-Regular.ttf` with zero host OS font discovery.
 */
export function buildSyntheticVariableFont(options?: {
  readonly family?: string;
  readonly postscript?: string;
  readonly axes?: readonly SyntheticVariableAxis[];
  readonly wghtAdvanceDelta?: number;
}): Uint8Array {
  const family = options?.family ?? DEFAULT_SYNTHETIC_VARIABLE_FAMILY;
  const postscript = options?.postscript ?? "TestVariableSans-Regular";
  const axes: readonly SyntheticVariableAxis[] = options?.axes ?? [
    { tag: "wght", min: 100, default: 400, max: 900 },
  ];
  const wghtAdvanceDelta = options?.wghtAdvanceDelta ?? 200;

  const baseBytes = new Uint8Array(readFileSync(BASE_FONT_PATH));
  const { version, tables } = readSfntTables(baseBytes);
  const filtered = tables.filter((t) => t.tag !== "name" && t.tag !== "fvar" && t.tag !== "HVAR");

  filtered.push(
    {
      tag: "name",
      tagBytes: asciiTagBytes("name"),
      data: buildUtf16NameTable(family, "Regular", postscript),
    },
    {
      tag: "fvar",
      tagBytes: asciiTagBytes("fvar"),
      data: buildFvarTable(axes),
    },
  );

  const wghtIdx = axes.findIndex((axis) => axis.tag === "wght");
  if (wghtIdx >= 0 && wghtAdvanceDelta !== 0) {
    filtered.push({
      tag: "HVAR",
      tagBytes: asciiTagBytes("HVAR"),
      data: buildUniformWghtHvar(axes.length, wghtIdx, wghtAdvanceDelta),
    });
  }

  return buildSfnt(version, filtered);
}
