import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { readLeb128U32, stripWasmNameSection } from "../../scripts/build-wasm.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const WASM_HEADER = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);

function encodeLeb128U32(value: number): number[] {
  const out: number[] = [];
  let remaining = value >>> 0;
  do {
    let byte = remaining & 0x7f;
    remaining >>>= 7;
    if (remaining !== 0) {
      byte |= 0x80;
    }
    out.push(byte);
  } while (remaining !== 0);
  return out;
}

function concatBytes(...parts: readonly Uint8Array[]): Uint8Array {
  let total = 0;
  for (const part of parts) {
    total += part.byteLength;
  }
  const out = new Uint8Array(total);
  let cursor = 0;
  for (const part of parts) {
    out.set(part, cursor);
    cursor += part.byteLength;
  }
  return out;
}

function makeStandardSection(id: number, payload: readonly number[]): Uint8Array {
  return new Uint8Array([id, ...encodeLeb128U32(payload.length), ...payload]);
}

function makeCustomSection(name: string, body: readonly number[]): Uint8Array {
  const nameBytes = new TextEncoder().encode(name);
  const payload = [...encodeLeb128U32(nameBytes.length), ...nameBytes, ...body];
  return new Uint8Array([0x00, ...encodeLeb128U32(payload.length), ...payload]);
}

function readCustomSections(wasmBytes: Uint8Array, targetName: string): readonly Uint8Array[] {
  const decoder = new TextDecoder("utf-8", { fatal: true });
  const results: Uint8Array[] = [];
  let pos = WASM_HEADER.length;
  while (pos < wasmBytes.length) {
    const sectionId = wasmBytes[pos];
    if (sectionId === undefined) {
      throw new Error(`unexpected EOF reading section id at ${pos}`);
    }
    pos += 1;
    const { value: payloadSize, nextOffset: payloadStart } = readLeb128U32(wasmBytes, pos);
    const sectionEnd = payloadStart + payloadSize;
    if (sectionId === 0) {
      const payload = wasmBytes.subarray(payloadStart, sectionEnd);
      const { value: nameLen, nextOffset: nameStart } = readLeb128U32(payload, 0);
      const sectionName = decoder.decode(payload.subarray(nameStart, nameStart + nameLen));
      if (sectionName === targetName) {
        results.push(payload.subarray(nameStart + nameLen));
      }
    }
    pos = sectionEnd;
  }
  return results;
}

function readTargetFeaturesFromWasm(
  wasmBytes: Uint8Array,
): readonly { readonly prefix: string; readonly name: string }[] {
  const sections = readCustomSections(wasmBytes, "target_features");
  const features: { readonly prefix: string; readonly name: string }[] = [];
  const decoder = new TextDecoder("utf-8", { fatal: true });
  for (const bytes of sections) {
    const { value: count, nextOffset: start } = readLeb128U32(bytes, 0);
    let offset = start;
    for (let i = 0; i < count; i += 1) {
      const prefixByte = bytes[offset];
      if (prefixByte === undefined) {
        throw new Error("unexpected EOF reading target_features prefix");
      }
      offset += 1;
      const { value: len, nextOffset: nameStart } = readLeb128U32(bytes, offset);
      const name = decoder.decode(bytes.subarray(nameStart, nameStart + len));
      offset = nameStart + len;
      features.push({ prefix: String.fromCharCode(prefixByte), name });
    }
  }
  return features;
}

describe("scripts/build-wasm.mjs LEB128 and name-section stripping", () => {
  it("decodes boundary u32 LEB128 values, valid 5-byte overlong 0, and non-zero offsets", () => {
    expect(readLeb128U32(new Uint8Array([0x00]), 0)).toEqual({ value: 0, nextOffset: 1 });
    expect(readLeb128U32(new Uint8Array([0x7f]), 0)).toEqual({ value: 127, nextOffset: 1 });
    expect(readLeb128U32(new Uint8Array([0x80, 0x01]), 0)).toEqual({ value: 128, nextOffset: 2 });
    expect(readLeb128U32(new Uint8Array([0xff, 0xff, 0xff, 0xff, 0x0f]), 0)).toEqual({
      value: 0xffffffff,
      nextOffset: 5,
    });
    expect(readLeb128U32(new Uint8Array([0x80, 0x80, 0x80, 0x80, 0x00]), 0)).toEqual({
      value: 0,
      nextOffset: 5,
    });

    // Non-zero offset inside a larger buffer.
    const prefixed = new Uint8Array([0xaa, 0xbb, 0xe5, 0x8e, 0x26, 0xcc]);
    expect(readLeb128U32(prefixed, 2)).toEqual({ value: 624_485, nextOffset: 5 });
  });

  it("rejects 5th-byte u32 overflow bits, 6-byte continuations, truncated EOF, and out-of-bounds offsets", () => {
    for (const fifthByte of [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x7f, 0x1f]) {
      expect(() => readLeb128U32(new Uint8Array([0x80, 0x80, 0x80, 0x80, fifthByte]), 0)).toThrow(
        /Invalid LEB128 u32/,
      );
      expect(() => readLeb128U32(new Uint8Array([0xff, 0xff, 0xff, 0xff, fifthByte]), 0)).toThrow(
        /Invalid LEB128 u32/,
      );
    }

    // 6-byte continuation.
    expect(() => readLeb128U32(new Uint8Array([0x80, 0x80, 0x80, 0x80, 0x80, 0x01]), 0)).toThrow(
      /Invalid LEB128 u32/,
    );

    // Truncated 1..4-byte streams -> Unexpected EOF.
    expect(() => readLeb128U32(new Uint8Array([0x80]), 0)).toThrow(/Unexpected EOF/);
    expect(() => readLeb128U32(new Uint8Array([0x80, 0x80, 0x80, 0x80]), 0)).toThrow(
      /Unexpected EOF/,
    );

    // Out-of-bounds offsets -> Unexpected EOF.
    expect(() => readLeb128U32(new Uint8Array(0), 0)).toThrow(/Unexpected EOF/);
    expect(() => readLeb128U32(new Uint8Array([0x01, 0x02]), 2)).toThrow(/Unexpected EOF/);
    expect(() => readLeb128U32(new Uint8Array([0x01, 0x02]), 5)).toThrow(/Unexpected EOF/);
    expect(() => readLeb128U32(new Uint8Array([0x01, 0x02]), -1)).toThrow(/Unexpected EOF/);
  });

  it("strips single or multiple 'name' sections, handles non-zero byteOffset subarrays, and preserves all other sections bit-for-bit", () => {
    // Minimal 8-byte header-only module passes through untouched.
    expect(stripWasmNameSection(WASM_HEADER)).toEqual(WASM_HEADER);

    const typeSec = makeStandardSection(1, [0x01, 0x60, 0x00, 0x00]);
    const producersSec = makeCustomSection("producers", [0x00]);
    const nameSec1 = makeCustomSection("name", [0x01, 0x02, 0x00, 0x00]);
    const targetFeaturesSec = makeCustomSection(
      "target_features",
      [0x01, 0x2b, 0x06, 0x73, 0x69, 0x6d, 0x64, 0x31, 0x32],
    );
    const name2Sec = makeCustomSection("name2", [0xde, 0xad, 0xbe, 0xef]);
    const nameSec2 = makeCustomSection("name", [0x02, 0x01, 0x00]);

    const expected = concatBytes(WASM_HEADER, typeSec, producersSec, targetFeaturesSec, name2Sec);
    const withSingleName = concatBytes(
      WASM_HEADER,
      typeSec,
      producersSec,
      nameSec1,
      targetFeaturesSec,
      name2Sec,
    );
    const withMultipleNames = concatBytes(
      WASM_HEADER,
      nameSec1,
      typeSec,
      producersSec,
      targetFeaturesSec,
      name2Sec,
      nameSec2,
    );

    expect(stripWasmNameSection(withSingleName)).toEqual(expected);
    expect(stripWasmNameSection(withMultipleNames)).toEqual(expected);

    // Non-zero byteOffset subarray view.
    const padded = new Uint8Array(withMultipleNames.byteLength + 19);
    padded.fill(0xfe);
    padded.set(withMultipleNames, 11);
    const subarrayView = padded.subarray(11, 11 + withMultipleNames.byteLength);
    expect(subarrayView.byteOffset).toBe(11);
    expect(stripWasmNameSection(subarrayView)).toEqual(expected);
  });

  it("rejects bad headers, invalid UTF-8 names, 0-byte custom sections, truncated sections, and overflowing LEB128 lengths", () => {
    // Bad headers.
    expect(() => stripWasmNameSection(new Uint8Array(0))).toThrow(/shorter than 8-byte header/);
    expect(() => stripWasmNameSection(new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01]))).toThrow(
      /shorter than 8-byte header/,
    );
    expect(() =>
      stripWasmNameSection(new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x02, 0x00, 0x00, 0x00])),
    ).toThrow(/header mismatch/);

    // Invalid UTF-8 custom section name.
    const invalidUtf8Custom = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x00, 0x04, 0x02, 0xff, 0xfe, 0x00]),
    );
    expect(() => stripWasmNameSection(invalidUtf8Custom)).toThrow(TypeError);

    // 0-byte custom section at EOF and mid-module.
    const zeroCustomEof = concatBytes(WASM_HEADER, new Uint8Array([0x00, 0x00]));
    expect(() => stripWasmNameSection(zeroCustomEof)).toThrow(/empty payload/);

    const zeroCustomMid = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x00, 0x00]),
      makeStandardSection(1, [0x00]),
    );
    expect(() => stripWasmNameSection(zeroCustomMid)).toThrow(/empty payload/);

    // Truncated standard section payload.
    const truncatedStandard = concatBytes(WASM_HEADER, new Uint8Array([0x01, 0x05, 0x00, 0x01]));
    expect(() => stripWasmNameSection(truncatedStandard)).toThrow(/exceeds EOF/);

    // Custom section name length exceeding section bounds.
    const truncatedCustomName = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x00, 0x03, 0x04, 0x6e, 0x61]),
    );
    expect(() => stripWasmNameSection(truncatedCustomName)).toThrow(/exceeds section bounds/);

    // Truncated LEB128 name length inside a custom section followed by another section.
    const truncatedCustomLeb = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x00, 0x01, 0x80]),
      makeStandardSection(1, [0x00]),
    );
    expect(() => stripWasmNameSection(truncatedCustomLeb)).toThrow(/Unexpected EOF/);

    // Overflowing LEB128 section length.
    const overflowSectionLen = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x01, 0x80, 0x80, 0x80, 0x80, 0x10]),
    );
    expect(() => stripWasmNameSection(overflowSectionLen)).toThrow(/Invalid LEB128 u32/);

    // Overflowing LEB128 custom section name length.
    const overflowNameLen = concatBytes(
      WASM_HEADER,
      new Uint8Array([0x00, 0x05, 0x80, 0x80, 0x80, 0x80, 0x10]),
    );
    expect(() => stripWasmNameSection(overflowNameLen)).toThrow(/Invalid LEB128 u32/);
  });

  it("verifies built release dist/wasm/f10_wasm_bg.wasm has zero 'name' custom sections and retains +simd128", () => {
    const wasmBytes = new Uint8Array(
      readFileSync(resolve(REPO_ROOT, "dist/wasm/f10_wasm_bg.wasm")),
    );
    expect(readCustomSections(wasmBytes, "name")).toHaveLength(0);

    const features = readTargetFeaturesFromWasm(wasmBytes);
    expect(features.some((f) => f.prefix === "+" && f.name === "simd128")).toBe(true);

    // Stripping an already-stripped release binary is a bit-for-bit identity operation.
    expect(Buffer.compare(stripWasmNameSection(wasmBytes), wasmBytes)).toBe(0);
  });
});
