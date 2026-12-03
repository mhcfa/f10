import { spawnSync } from "node:child_process";
import { rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const WASM_OUT_DIR = join(REPO_ROOT, "dist", "wasm");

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

rmSync(join(WASM_OUT_DIR, ".gitignore"), { force: true });
rmSync(join(WASM_OUT_DIR, "package.json"), { force: true });
