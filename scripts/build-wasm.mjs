import { spawnSync } from "node:child_process";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const WASM_OUT_DIR = join(REPO_ROOT, "dist", "wasm");
const WASM_MAGIC_HEADER = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

/**
 * Decodes an unsigned 32-bit LEB128 integer from `bytes` starting at `offset`.
 * @param {Uint8Array} bytes
 * @param {number} offset
 * @returns {{ value: number; nextOffset: number }}
 */
export function readLeb128U32(bytes, offset) {
  let value = 0;
  let shift = 0;
  let pos = offset;

  for (let i = 0; i < 5; i += 1) {
    const byte = bytes[pos];
    if (byte === undefined) {
      throw new Error(`Unexpected EOF while decoding LEB128 at byte ${pos}`);
    }
    if (i === 4 && (byte & 0xf0) !== 0) {
      throw new Error(`Invalid LEB128 u32 at byte ${offset}`);
    }
    pos += 1;
    value |= (byte & 0x7f) << shift;
    if ((byte & 0x80) === 0) {
      return { value: value >>> 0, nextOffset: pos };
    }
    shift += 7;
  }

  throw new Error(`Invalid LEB128 u32 at byte ${offset}`);
}

/**
 * Strips the non-semantic `"name"` custom section from a compiled WebAssembly binary
 * after `wasm-bindgen` has already processed `target_features`.
 * @param {Uint8Array} bytes
 * @returns {Uint8Array}
 */
export function stripWasmNameSection(bytes) {
  if (bytes.length < WASM_MAGIC_HEADER.length) {
    throw new Error("Invalid WASM binary: shorter than 8-byte header");
  }
  for (let i = 0; i < WASM_MAGIC_HEADER.length; i += 1) {
    if (bytes[i] !== WASM_MAGIC_HEADER[i]) {
      throw new Error("Invalid WASM binary: header mismatch");
    }
  }

  const decoder = new TextDecoder("utf-8", { fatal: true });
  /** @type {Uint8Array[]} */
  const chunks = [bytes.subarray(0, WASM_MAGIC_HEADER.length)];
  let pos = WASM_MAGIC_HEADER.length;

  while (pos < bytes.length) {
    const sectionStart = pos;
    const sectionId = bytes[pos];
    if (sectionId === undefined) {
      throw new Error(`Unexpected EOF reading section id at byte ${pos}`);
    }
    pos += 1;
    const { value: payloadSize, nextOffset: payloadStart } = readLeb128U32(bytes, pos);
    const sectionEnd = payloadStart + payloadSize;
    if (sectionEnd > bytes.length) {
      throw new Error(`WASM section ${sectionId} exceeds EOF (${sectionEnd} > ${bytes.length})`);
    }

    let dropSection = false;
    if (sectionId === 0) {
      if (payloadSize === 0) {
        throw new Error(`WASM custom section at byte ${sectionStart} has empty payload`);
      }
      const payload = bytes.subarray(payloadStart, sectionEnd);
      const { value: nameLen, nextOffset: nameStart } = readLeb128U32(payload, 0);
      const nameEnd = nameStart + nameLen;
      if (nameEnd > payload.length) {
        throw new Error(`WASM custom section name exceeds section bounds at byte ${payloadStart}`);
      }
      const sectionName = decoder.decode(payload.subarray(nameStart, nameEnd));
      if (sectionName === "name") {
        dropSection = true;
      }
    }

    if (!dropSection) {
      chunks.push(bytes.subarray(sectionStart, sectionEnd));
    }
    pos = sectionEnd;
  }

  let totalLength = 0;
  for (const chunk of chunks) {
    totalLength += chunk.length;
  }
  const output = new Uint8Array(totalLength);
  let cursor = 0;
  for (const chunk of chunks) {
    output.set(chunk, cursor);
    cursor += chunk.length;
  }
  return output;
}

/**
 * Returns `true` when this script is invoked directly as the Node CLI entrypoint.
 * @returns {boolean}
 */
function isMainEntrypoint() {
  return (
    typeof process.argv[1] === "string" &&
    resolve(process.argv[1]) === fileURLToPath(import.meta.url)
  );
}

function main() {
  const args = process.argv.slice(2);
  let profileFlag = "--release";

  for (const arg of args) {
    if (arg === "--dev") {
      profileFlag = "--dev";
    } else if (arg === "--release") {
      profileFlag = "--release";
    } else {
      console.error(`Unknown argument: ${arg}. Expected --dev or --release.`);
      process.exit(1);
    }
  }

  const wasmPackArgs = [
    "build",
    "crates/f10-wasm",
    "--target",
    "web",
    "--no-opt",
    profileFlag,
    "--out-dir",
    "../../dist/wasm",
  ];

  const result = spawnSync("wasm-pack", wasmPackArgs, {
    cwd: REPO_ROOT,
    stdio: "inherit",
  });

  if (result.error !== undefined) {
    console.error(`Failed to invoke wasm-pack: ${result.error.message}`);
    process.exit(1);
  }

  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }

  if (profileFlag === "--release") {
    const wasmPath = join(WASM_OUT_DIR, "f10_wasm_bg.wasm");
    const stripped = stripWasmNameSection(new Uint8Array(readFileSync(wasmPath)));
    writeFileSync(wasmPath, stripped);
  }

  rmSync(join(WASM_OUT_DIR, ".gitignore"), { force: true });
  rmSync(join(WASM_OUT_DIR, "package.json"), { force: true });
}

if (isMainEntrypoint()) {
  main();
}
