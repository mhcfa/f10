import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  VARIATION_TABLE_TAGS,
  asciiTagBytes,
  buildSfnt,
  buildUtf16NameTable,
  readSfntTables,
} from "./sfnt.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const BASE_FONT_PATH = resolve(REPO_ROOT, "crates/f10-fonts/fonts/JetBrainsMono-Variable.ttf");

export const DEFAULT_SYNTHETIC_CJK_FAMILY = "Test CJK";
export const DEFAULT_SYNTHETIC_CJK_CHARS = "中文测试收入亿元峰值目标年度季度基准情景乐观";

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

/**
 * Builds a deterministic, hermetic in-memory static TrueType `.ttf` mapping the requested BMP CJK
 * codepoints to valid non-zero glyphs from bundled `JetBrainsMono-Variable.ttf`, mirroring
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
  const filtered = tables.filter(
    (t) => t.tag !== "name" && t.tag !== "cmap" && !VARIATION_TABLE_TAGS.has(t.tag),
  );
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
