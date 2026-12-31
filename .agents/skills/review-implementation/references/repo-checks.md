# f10 Repository Checks

Repo-specific verification gates and boundary checks for `f10`, supplementing `AGENTS.md` and `docs/architecture.md`.

## Verification commands

- After Rust or WASM changes, build the WASM and TypeScript package before running TS checks or tests: `pnpm build`.
- After editing `ts/skills/f10-reporting/`, copy packaged skills before running tests: `pnpm run copy:skills`.
- Run the TypeScript check, lint, format, unit test, and WASM smoke suite: `pnpm typecheck && pnpm lint && pnpm format:check && pnpm test && node crates/f10-wasm/tests/wasm_smoke.mjs`.
- When Rust code changes, run the CI feature-matrix Clippy and test gates in addition to default `cargo test` and `cargo clippy --all-targets -- -D warnings`:
  - `cargo clippy --no-default-features --all-targets -- -D warnings`
  - `cargo clippy -p f10-core --no-default-features --features svg --all-targets -- -D warnings`
  - `cargo clippy -p f10-core --no-default-features --features pptx --all-targets -- -D warnings`
  - `cargo clippy -p f10-core --no-default-features --features raster --all-targets -- -D warnings`
  - `cargo clippy -p f10-core --no-default-features --features raster,svg --all-targets -- -D warnings`
  - `cargo clippy -p f10-wasm --target wasm32-unknown-unknown -- -D warnings`
  - `cargo test --no-default-features`
  - `cargo test -p f10-core --no-default-features --features <svg|pptx|raster|raster,svg>`

## Cross-language and package boundaries

- Keep `crates/f10-core/src/error.rs` (`ErrorCode`), `crates/f10-wasm`, and `ts/src/errors.ts` (`CORE_ERROR_CODES`) synced 1:1.
- Keep `ts/src/wasm-contract.d.ts` aligned with `crates/f10-wasm` exports without adding `any`.
- Keep root `"f10-engine"` (`dist/index.js`) and browser `"f10-engine/video"` (`dist/video/index.js`) free of `node:*` imports, and keep `"."` free of `/video/` imports, `RasterSession`, and raw animation wire DTOs.
- Verify package export counts and surface parity via `ts/tests/video/package-exports.test.ts` and `ts/tests/skills.test.ts`.
- Keep `crates/f10-core/src/lib.rs` narrow so internal modules (`compiler/`, `charts/`) and backend crates (`parley`, `krilla`, `skrifa`, `tiny_skia`, `resvg`) never leak through public exports.

## Hermeticity, determinism, and packaged docs

- Keep `f10-core` and `f10-wasm` free of filesystem I/O, subprocesses, host OS font discovery, wall-clock timestamps, and `unsafe` code (`unsafe_code = "forbid"`).
- When modifying layout, PDF, PPTX, raster, or morph output, confirm native-vs-WASM SIMD128 byte parity via `wasm_smoke.mjs` and parity tests.
- When changing public SDK, CLI, table, chart, theme, video, or morph contracts, update `ts/skills/f10-reporting/` alongside `docs/architecture.md`, run `pnpm run copy:skills`, and confirm `pnpm format:check` and `ts/tests/skills.test.ts` pass (`oxfmt` formats `ts/skills/**`, while `.oxfmtrc.json` ignores `docs/**` and `.agents/**`).
