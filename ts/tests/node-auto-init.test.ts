import { spawn } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterAll, beforeAll, describe, expect, it } from "vitest";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_DIR = resolve(REPO_ROOT, "dist");
const DIST_INDEX_URL = pathToFileURL(resolve(DIST_DIR, "index.js")).href;
const DIST_NODE_ROOT_URL = pathToFileURL(resolve(DIST_DIR, "node/root.js")).href;
const DIST_NODE_INDEX_URL = pathToFileURL(resolve(DIST_DIR, "node/index.js")).href;
const DIST_RUNTIME_URL = pathToFileURL(resolve(DIST_DIR, "runtime.js")).href;
const WASM_PATH = resolve(DIST_DIR, "wasm/f10_wasm_bg.wasm");

let consumerDir = "";

interface NodeRunResult {
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}

function runNodeScript(
  scriptName: string,
  source: string,
  cwd: string = consumerDir,
  nodeArgs: readonly string[] = [],
): Promise<NodeRunResult> {
  const scriptPath = join(cwd, scriptName);
  writeFileSync(scriptPath, source, "utf8");
  return new Promise<NodeRunResult>((resolveRun, rejectRun) => {
    const child = spawn(process.execPath, [...nodeArgs, scriptPath], {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    child.stdout.setEncoding("utf8");
    child.stderr.setEncoding("utf8");
    child.stdout.on("data", (chunk: string) => {
      stdout += chunk;
    });
    child.stderr.on("data", (chunk: string) => {
      stderr += chunk;
    });
    child.once("error", rejectRun);
    child.once("close", (code) => {
      resolveRun({ exitCode: code ?? -1, stdout, stderr });
    });
  });
}

function collectTransitiveGraph(entryFile: string): {
  readonly files: readonly string[];
  readonly specifiers: readonly string[];
} {
  const visited = new Set<string>();
  const specifiers = new Set<string>();
  const queue = [entryFile];
  const importRe = /(?:import|export)\s+(?:[^"']*?\s+from\s+)?["']([^"']+)["']/g;

  while (queue.length > 0) {
    const file = queue.pop();
    if (file === undefined || visited.has(file)) {
      continue;
    }
    visited.add(file);
    const source = readFileSync(file, "utf8");
    for (const match of source.matchAll(importRe)) {
      const spec = match[1];
      if (spec === undefined) {
        continue;
      }
      specifiers.add(spec);
      if (spec.startsWith(".")) {
        queue.push(resolve(dirname(file), spec));
      } else if (spec === "#f10-wasm") {
        queue.push(resolve(DIST_DIR, "wasm/f10_wasm.js"));
      }
    }
  }
  return { files: [...visited].toSorted(), specifiers: [...specifiers].toSorted() };
}

beforeAll(() => {
  consumerDir = mkdtempSync(join(tmpdir(), "f10-node-auto-init-"));
  const nodeModulesDir = join(consumerDir, "node_modules");
  mkdirSync(nodeModulesDir, { recursive: true });
  symlinkSync(REPO_ROOT, join(nodeModulesDir, "f10-engine"), "dir");
});

afterAll(() => {
  if (consumerDir.length > 0) {
    rmSync(consumerDir, { recursive: true, force: true });
  }
});

describe("Scenario 3: Root 'f10-engine' conditional Node auto-init, export parity, and browser isolation", () => {
  it("matches runtime export keys and exact object/class references between dist/node/root.js and dist/index.js without leaking internal seam helpers", async () => {
    const result = await runNodeScript(
      "export-parity.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import * as pkgRoot from "f10-engine";`,
        `import * as pkgNode from "f10-engine/node";`,
        `import * as distBrowser from ${JSON.stringify(DIST_INDEX_URL)};`,
        `import * as distNodeRoot from ${JSON.stringify(DIST_NODE_ROOT_URL)};`,
        `import * as distNodeIndex from ${JSON.stringify(DIST_NODE_INDEX_URL)};`,
        `const browserKeys = Object.keys(distBrowser).sort();`,
        `const rootKeys = Object.keys(distNodeRoot).sort();`,
        `const pkgRootKeys = Object.keys(pkgRoot).sort();`,
        `assert.deepStrictEqual(rootKeys, browserKeys);`,
        `assert.deepStrictEqual(pkgRootKeys, browserKeys);`,
        `for (const key of browserKeys) {`,
        `  assert.strictEqual(Object.is(distNodeRoot[key], distBrowser[key]), true, \`mismatch on \${key}\`);`,
        `  assert.strictEqual(Object.is(pkgRoot[key], distBrowser[key]), true, \`pkg mismatch on \${key}\`);`,
        `}`,
        `assert.strictEqual(pkgRoot.isInitialized(), false);`,
        `for (const internalName of [`,
        `  "registerAutoInit",`,
        `  "isInitPending",`,
        `  "assertLiveCompiledDocument",`,
        `  "writeOutputBytesToFile",`,
        `  "resolveOutputPath",`,
        `  "splitBaseDirOption",`,
        `  "persistOutputBytes",`,
        `  "writePdfBytesToFile",`,
        `  "formatUnknownValue",`,
        `  "describeError",`,
        `  "BASE_DIR_OPTION_KEYS",`,
        `  "assertAllowedKeys",`,
        `  "assertObjectInput",`,
        `  "assertObjectWithKeys",`,
        `  "assertOptionalObjectWithKeys",`,
        `  "assertArrayInput",`,
        `  "keysOf",`,
        `  "assertPlainOptions",`,
        `  "assertOptionalBaseDir",`,
        `  "parseBaseDirOptions",`,
        `  "getOwnProperty",`,
        `  "serializeDocumentValue",`,
        `  "snapshotFontSet",`,
        `  "snapshotImageAssets",`,
        `  "compileSpecJson",`,
        `  "unwrapCompiledDocument",`,
        `  "callWasm",`,
        `  "parseJson",`,
        `  "serializeOptionsJson",`,
        `  "assertJsonAllowedKeys",`,
        `  "isNonNegativeInt",`,
        `  "isPositiveU32",`,
        `  "isSeverity",`,
        `  "RasterSession",`,
        `  "openRasterSession",`,
        `  "checkTextFills",`,
        `  "TEXT_FILL_DIAGNOSTIC_CODES",`,
        `  "isTextFillDiagnosticCode",`,
        `  "CAPTION_DIAGNOSTIC_CODES",`,
        `  "isCaptionDiagnosticCode",`,
        `  "extractBuiltDocumentInput",`,
        `  "resolveFontSourceEntries",`,
        `  "createNodeFontSourceResolver",`,
        `  "readFontPathBytes",`,
        `  "hydrateRawAssetManifest",`,
        `]) {`,
        `  assert.strictEqual(internalName in distBrowser, false, \`leaked \${internalName} in dist/index.js\`);`,
        `  assert.strictEqual(internalName in distNodeRoot, false, \`leaked \${internalName} in dist/node/root.js\`);`,
        `  assert.strictEqual(internalName in distNodeIndex, false, \`leaked \${internalName} in dist/node/index.js\`);`,
        `}`,
        `assert.strictEqual(typeof pkgNode.savePptx, "function");`,
        `assert.strictEqual("savePptx" in distBrowser, false);`,
        `assert.strictEqual("savePptx" in distNodeRoot, false);`,
        `assert.strictEqual(typeof pkgNode.savePng, "function");`,
        `assert.strictEqual("savePng" in distBrowser, false);`,
        `assert.strictEqual("savePng" in distNodeRoot, false);`,
        `assert.strictEqual(Object.is(distNodeRoot.hasPptxSupport, distBrowser.hasPptxSupport), true);`,
        `assert.strictEqual("hasPptxSupport" in pkgNode, false);`,
        `assert.strictEqual(Object.is(distNodeRoot.hasRasterSupport, distBrowser.hasRasterSupport), true);`,
        `assert.strictEqual("hasRasterSupport" in pkgNode, false);`,
        `assert.strictEqual("rasterSession" in pkgRoot.CompiledDocument.prototype, false);`,
        `assert.strictEqual("checkCaptions" in pkgRoot.CompiledDocument.prototype, false);`,
        `assert.strictEqual(typeof pkgRoot.CompiledDocument.prototype.emitPng, "function");`,
        `assert.strictEqual(typeof pkgRoot.CompiledDocument.prototype.emitFrame, "function");`,
        `assert.strictEqual(Object.is(distNodeRoot.fontDir, distBrowser.fontDir), true);`,
        `assert.deepStrictEqual(pkgRoot.fontDir("fonts"), { type: "dir", path: "fonts" });`,
        `assert.strictEqual(pkgNode.compile, distNodeIndex.compile);`,
        `assert.strictEqual(Object.is(distNodeRoot.stackedHorizontalBars, distBrowser.stackedHorizontalBars), true);`,
        `assert.strictEqual("stackedHorizontalBars" in pkgNode, false);`,
        `assert.strictEqual("stackedHorizontalBars" in distNodeIndex, false);`,
        `const spec = pkgRoot.document({`,
        `  defaultPageSize: { width: 320, height: 180 },`,
        `  themes: {`,
        `    light: pkgRoot.theme({`,
        `      colors: { ink: "#111827" },`,
        `      fonts: { sans: ["Instrument Sans"] },`,
        `      textStyles: { body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" } },`,
        `    }),`,
        `  },`,
        `  defaultTheme: "light",`,
        `  pages: [pkgRoot.page({}, pkgRoot.text("body", "Parity"))],`,
        `});`,
        `// Pure builders do not trigger lazy WASM initialization.`,
        `assert.strictEqual(pkgRoot.isInitialized(), false);`,
        `const compiled = pkgNode.compile(spec);`,
        `try {`,
        `  assert.strictEqual(compiled instanceof pkgRoot.CompiledDocument, true);`,
        `  assert.strictEqual(compiled instanceof distBrowser.CompiledDocument, true);`,
        `  assert.strictEqual(pkgRoot.isInitialized(), true);`,
        `  assert.strictEqual(distBrowser.isInitialized(), true);`,
        `} finally {`,
        `  compiled.dispose();`,
        `}`,
        `// Root "f10-engine" compile() continues rejecting assetFile() even in Node.`,
        `const withFile = pkgRoot.builtDocument({ spec, assets: { hero: pkgRoot.assetFile("hero.png") } });`,
        `let caught = null;`,
        `try {`,
        `  pkgRoot.compile(withFile);`,
        `} catch (err) {`,
        `  caught = err;`,
        `}`,
        `assert.strictEqual(caught instanceof pkgRoot.F10Error, true);`,
        `assert.strictEqual(caught.code, "INVALID_VALUE");`,
        `assert.strictEqual(Object.hasOwn(caught, "astPath"), false);`,
        `console.log("ok");`,
      ].join("\n"),
    );

    expect(result.stderr).toBe("");
    expect(result.exitCode).toBe(0);
    expect(result.stdout.trim()).toBe("ok");
  });

  it("lazily auto-initializes every runtime entrypoint in its own fresh Node subprocess via 'f10-engine'", async () => {
    const entrypoints: readonly (readonly [string, string])[] = [
      ["hasBundledFonts", `assert.strictEqual(f10.hasBundledFonts(), true);`],
      ["hasPptxSupport", `assert.strictEqual(f10.hasPptxSupport(), true);`],
      ["hasRasterSupport", `assert.strictEqual(f10.hasRasterSupport(), true);`],
      ["hasSvgSupport", `assert.strictEqual(f10.hasSvgSupport(), true);`],
      ["formatNumber", `assert.strictEqual(f10.formatNumber(1234.5, "\${:,.1f}M"), "$1,234.5M");`],
      [
        "formatSignedDelta",
        `assert.strictEqual(f10.formatSignedDelta(38, "\${:(,.0f}M"), "+$38M");`,
      ],
      [
        "newFontSet",
        `const fs = new f10.FontSet(); assert.strictEqual(fs.blobCount(), 0); fs.dispose();`,
      ],
      [
        "withBundledLatin",
        `const fs = f10.FontSet.withBundledLatin(); assert.strictEqual(fs.blobCount(), 6); fs.dispose();`,
      ],
      [
        "newImageAssets",
        `const imgs = new f10.ImageAssets(); assert.strictEqual(imgs.isEmpty(), true); imgs.dispose();`,
      ],
      [
        "compile",
        [
          `const doc = f10.compile(f10.document({`,
          `  defaultPageSize: { width: 320, height: 180 },`,
          `  themes: {`,
          `    light: f10.theme({`,
          `      colors: { ink: "#111827" },`,
          `      fonts: { sans: ["Instrument Sans"] },`,
          `      textStyles: { body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" } },`,
          `    }),`,
          `  },`,
          `  defaultTheme: "light",`,
          `  pages: [f10.page({}, f10.text("body", "Auto init"))],`,
          `}));`,
          `assert.strictEqual(doc.hasErrors(), false);`,
          `doc.dispose();`,
        ].join("\n"),
      ],
    ];

    const runs = await Promise.all(
      entrypoints.map(([name, body]) =>
        runNodeScript(
          `lazy-${name}.mjs`,
          [
            `import assert from "node:assert/strict";`,
            `import * as f10 from "f10-engine";`,
            `assert.strictEqual(f10.isInitialized(), false);`,
            `assert.strictEqual(f10.isInitialized(), false);`,
            body,
            `assert.strictEqual(f10.isInitialized(), true);`,
            `console.log(${JSON.stringify(name)});`,
          ].join("\n"),
        ).then((res) => ({ name, res })),
      ),
    );

    for (const { name, res } of runs) {
      expect(res.stderr, `stderr for ${name}`).toBe("");
      expect(res.exitCode, `exitCode for ${name}`).toBe(0);
      expect(res.stdout.trim()).toBe(name);
    }
  });

  it("routes no-arg await init() through initNode() without fetch, lets explicit init(delayedResponse) take precedence with INIT_IN_PROGRESS guards, and never throws synchronously on hook failure", async () => {
    const noArgInit = await runNodeScript(
      "no-arg-init.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { hasBundledFonts, init, isInitialized } from "f10-engine";`,
        `assert.strictEqual(isInitialized(), false);`,
        `globalThis.fetch = () => { throw new Error("fetch must not be called in Node"); };`,
        `await init();`,
        `assert.strictEqual(isInitialized(), true);`,
        `assert.strictEqual(hasBundledFonts(), true);`,
        `console.log("ok");`,
      ].join("\n"),
    );
    expect(noArgInit.stderr).toBe("");
    expect(noArgInit.exitCode).toBe(0);
    expect(noArgInit.stdout.trim()).toBe("ok");

    const explicitInit = await runNodeScript(
      "explicit-delayed-init.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { readFileSync } from "node:fs";`,
        `import * as f10 from "f10-engine";`,
        `import { initNode } from "f10-engine/node";`,
        `const wasmBytes = new Uint8Array(readFileSync(${JSON.stringify(WASM_PATH)}));`,
        `let release;`,
        `const gate = new Promise((r) => { release = r; });`,
        `const stream = new ReadableStream({`,
        `  async start(controller) {`,
        `    await gate;`,
        `    controller.enqueue(wasmBytes);`,
        `    controller.close();`,
        `  },`,
        `});`,
        `const delayedResponse = new Response(stream, {`,
        `  status: 200,`,
        `  headers: { "Content-Type": "application/wasm" },`,
        `});`,
        `const spec = f10.document({`,
        `  defaultPageSize: { width: 200, height: 100 },`,
        `  themes: {`,
        `    light: f10.theme({`,
        `      colors: { ink: "#111827" },`,
        `      fonts: { sans: ["Instrument Sans"] },`,
        `      textStyles: { body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" } },`,
        `    }),`,
        `  },`,
        `  defaultTheme: "light",`,
        `  pages: [f10.page({}, f10.text("body", "Hi"))],`,
        `});`,
        `const pending = f10.init(delayedResponse);`,
        `assert.strictEqual(f10.isInitialized(), false);`,
        `const calls = [`,
        `  () => f10.hasBundledFonts(),`,
        `  () => f10.hasPptxSupport(),`,
        `  () => f10.hasRasterSupport(),`,
        `  () => f10.hasSvgSupport(),`,
        `  () => f10.formatNumber(1),`,
        `  () => f10.formatSignedDelta(1),`,
        `  () => new f10.FontSet(),`,
        `  () => f10.FontSet.withBundledLatin(),`,
        `  () => new f10.ImageAssets(),`,
        `  () => f10.compile(spec),`,
        `  () => f10.initSync(wasmBytes),`,
        `  () => initNode(),`,
        `];`,
        `for (const call of calls) {`,
        `  let caught = null;`,
        `  try { call(); } catch (err) { caught = err; }`,
        `  assert.strictEqual(caught instanceof f10.F10Error, true);`,
        `  assert.strictEqual(caught.code, "INIT_IN_PROGRESS");`,
        `  assert.strictEqual(Object.hasOwn(caught, "astPath"), false);`,
        `}`,
        `assert.strictEqual(f10.init(), pending);`,
        `release();`,
        `await pending;`,
        `assert.strictEqual(f10.isInitialized(), true);`,
        `assert.strictEqual(f10.formatNumber(12.5), "12.5");`,
        `console.log("ok");`,
      ].join("\n"),
    );
    expect(explicitInit.stderr).toBe("");
    expect(explicitInit.exitCode).toBe(0);
    expect(explicitInit.stdout.trim()).toBe("ok");

    const explicitSync = await runNodeScript(
      "explicit-sync-init.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { readFileSync } from "node:fs";`,
        `import { formatNumber, initSync, isInitialized } from "f10-engine";`,
        `assert.strictEqual(isInitialized(), false);`,
        `initSync(new Uint8Array(readFileSync(${JSON.stringify(WASM_PATH)})));`,
        `assert.strictEqual(isInitialized(), true);`,
        `assert.strictEqual(formatNumber(99.5), "99.5");`,
        `console.log("ok");`,
      ].join("\n"),
    );
    expect(explicitSync.stderr).toBe("");
    expect(explicitSync.exitCode).toBe(0);
    expect(explicitSync.stdout.trim()).toBe("ok");

    // Failing auto-init hook must reject init() asynchronously (never throw synchronously).
    const failingHook = await runNodeScript(
      "failing-auto-init.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { init, isInitialized, registerAutoInit } from ${JSON.stringify(DIST_RUNTIME_URL)};`,
        `const boom = new Error("disk unreadable");`,
        `registerAutoInit(() => { throw boom; });`,
        `const promise = init();`,
        `assert.strictEqual(typeof promise.then, "function");`,
        `let caught = null;`,
        `try { await promise; } catch (err) { caught = err; }`,
        `assert.strictEqual(caught?.name, "F10Error");`,
        `assert.strictEqual(caught?.code, "INIT_FAILED");`,
        `assert.strictEqual(caught?.cause, boom);`,
        `assert.strictEqual(Object.hasOwn(caught, "astPath"), false);`,
        `assert.strictEqual(isInitialized(), false);`,
        `console.log("ok");`,
      ].join("\n"),
    );
    expect(failingHook.stderr).toBe("");
    expect(failingHook.exitCode).toBe(0);
    expect(failingHook.stdout.trim()).toBe("ok");
  });

  it("keeps 'browser' condition and dist/index.js free of node:* imports, dist/node imports, and process sniffing", async () => {
    const graph = collectTransitiveGraph(resolve(DIST_DIR, "index.js"));
    expect(graph.specifiers.filter((spec) => spec.startsWith("node:"))).toEqual([]);
    expect(graph.files.filter((file) => file.includes("/dist/node/"))).toEqual([]);

    // Non-WASM glue TS output files must have zero references to Node's global `process`.
    for (const file of graph.files) {
      if (file.endsWith("/wasm/f10_wasm.js")) {
        continue;
      }
      const source = readFileSync(file, "utf8");
      expect(source, `unexpected process reference in ${file}`).not.toMatch(/\bprocess\b/);
    }

    // Selecting the "browser" condition resolves "f10-engine" to dist/index.js without lazy auto-init.
    const browserCondRun = await runNodeScript(
      "browser-condition-pkg.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { realpathSync } from "node:fs";`,
        `import { fileURLToPath } from "node:url";`,
        `import { F10Error, hasBundledFonts, isInitialized } from "f10-engine";`,
        `assert.strictEqual(realpathSync(fileURLToPath(import.meta.resolve("f10-engine"))), realpathSync(fileURLToPath(${JSON.stringify(DIST_INDEX_URL)})));`,
        `assert.strictEqual(isInitialized(), false);`,
        `let caught = null;`,
        `try { hasBundledFonts(); } catch (err) { caught = err; }`,
        `assert.strictEqual(caught instanceof F10Error, true);`,
        `assert.strictEqual(caught.code, "NOT_INITIALIZED");`,
        `assert.strictEqual(Object.hasOwn(caught, "astPath"), false);`,
        `console.log("ok");`,
      ].join("\n"),
      consumerDir,
      ["--conditions=browser"],
    );
    expect(browserCondRun.stderr).toBe("");
    expect(browserCondRun.exitCode).toBe(0);
    expect(browserCondRun.stdout.trim()).toBe("ok");

    // Importing dist/index.js directly (without the Node auto-init root) stays strict browser-safe.
    const browserRun = await runNodeScript(
      "browser-condition.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import { F10Error, hasBundledFonts, isInitialized } from ${JSON.stringify(DIST_INDEX_URL)};`,
        `assert.strictEqual(isInitialized(), false);`,
        `let caught = null;`,
        `try { hasBundledFonts(); } catch (err) { caught = err; }`,
        `assert.strictEqual(caught instanceof F10Error, true);`,
        `assert.strictEqual(caught.code, "NOT_INITIALIZED");`,
        `assert.strictEqual(Object.hasOwn(caught, "astPath"), false);`,
        `console.log("ok");`,
      ].join("\n"),
    );
    expect(browserRun.stderr).toBe("");
    expect(browserRun.exitCode).toBe(0);
    expect(browserRun.stdout.trim()).toBe("ok");
  });

  it("wraps missing dist/wasm/f10_wasm_bg.wasm into F10Error('INIT_FAILED') with cause across initNode(), lazy formatNumber(), and no-arg init()", async () => {
    const isolatedRoot = mkdtempSync(join(tmpdir(), "f10-missing-wasm-"));
    try {
      const brokenPkg = join(isolatedRoot, "node_modules/f10-engine");
      mkdirSync(brokenPkg, { recursive: true });
      copyFileSync(resolve(REPO_ROOT, "package.json"), join(brokenPkg, "package.json"));
      cpSync(DIST_DIR, join(brokenPkg, "dist"), { recursive: true });
      rmSync(join(brokenPkg, "dist/wasm/f10_wasm_bg.wasm"));

      const result = await runNodeScript(
        "missing-wasm.mjs",
        [
          `import assert from "node:assert/strict";`,
          `import { F10Error, formatNumber, init, isInitialized } from "f10-engine";`,
          `import { initNode } from "f10-engine/node";`,
          `function assertInitFailed(err, label) {`,
          `  assert.strictEqual(err instanceof F10Error, true, \`\${label}: expected F10Error\`);`,
          `  assert.strictEqual(err.code, "INIT_FAILED", \`\${label}: expected INIT_FAILED\`);`,
          `  assert.strictEqual(err.cause instanceof Error, true, \`\${label}: expected Error cause\`);`,
          `  assert.strictEqual(Object.hasOwn(err, "astPath"), false, \`\${label}: unexpected astPath\`);`,
          `  assert.strictEqual(isInitialized(), false, \`\${label}: expected uninitialized\`);`,
          `}`,
          `let initNodeErr = null;`,
          `try { initNode(); } catch (err) { initNodeErr = err; }`,
          `assertInitFailed(initNodeErr, "initNode");`,
          `let lazyErr = null;`,
          `try { formatNumber(12.5); } catch (err) { lazyErr = err; }`,
          `assertInitFailed(lazyErr, "lazy formatNumber");`,
          `const initPromise = init();`,
          `assert.strictEqual(typeof initPromise.then, "function");`,
          `let asyncErr = null;`,
          `try { await initPromise; } catch (err) { asyncErr = err; }`,
          `assertInitFailed(asyncErr, "async no-arg init");`,
          `console.log("ok");`,
        ].join("\n"),
        isolatedRoot,
      );

      expect(result.stderr).toBe("");
      expect(result.exitCode).toBe(0);
      expect(result.stdout.trim()).toBe("ok");
    } finally {
      rmSync(isolatedRoot, { recursive: true, force: true });
    }
  });
});
