export const VARIATION_TABLE_TAGS: ReadonlySet<string> = new Set([
  "fvar",
  "gvar",
  "HVAR",
  "MVAR",
  "VVAR",
  "avar",
  "STAT",
  "cvar",
]);

export interface SfntTable {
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

export function asciiTagBytes(tag: string): Uint8Array {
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

export function readSfntTables(fontBytes: Uint8Array): {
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

export function buildUtf16NameTable(
  family: string,
  subfamily: string,
  postscript: string,
): Uint8Array {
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

export function buildSfnt(version: Uint8Array, inputTables: readonly SfntTable[]): Uint8Array {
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
