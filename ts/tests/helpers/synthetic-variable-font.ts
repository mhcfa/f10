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
const BASE_FONT_PATH = resolve(REPO_ROOT, "crates/f10-fonts/fonts/InstrumentSans-Variable.ttf");

export const DEFAULT_SYNTHETIC_VARIABLE_FAMILY = "Test Variable Sans";

export interface SyntheticVariableAxis {
  readonly tag: string;
  readonly min: number;
  readonly default: number;
  readonly max: number;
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

/**
 * Strips all OpenType variation tables (`fvar`, `gvar`, `HVAR`, `MVAR`, `VVAR`, `avar`, `STAT`,
 * `cvar`) from bundled `InstrumentSans-Variable.ttf` to produce a clean static TrueType fixture.
 */
export function buildSyntheticStaticFont(): Uint8Array {
  const baseBytes = new Uint8Array(readFileSync(BASE_FONT_PATH));
  const { version, tables } = readSfntTables(baseBytes);
  const filtered = tables.filter((t) => !VARIATION_TABLE_TAGS.has(t.tag));
  return buildSfnt(version, filtered);
}

/**
 * Builds a deterministic, hermetic in-memory TrueType variable font (`fvar` + `HVAR`)
 * from bundled `InstrumentSans-Variable.ttf` with zero host OS font discovery.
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
  const filtered = tables.filter((t) => t.tag !== "name" && !VARIATION_TABLE_TAGS.has(t.tag));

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
