import { spawn, spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import ts from "typescript";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  CORE_ERROR_CODES,
  ERROR_CODES,
  F10Error,
  FontSet,
  ImageAssets,
  box,
  document,
  page,
  text,
  theme,
} from "../../src/index.js";
import { compile } from "../../src/node/index.js";
import { checkVideo } from "../../src/node/video/check.js";
import { VIDEO_ERROR_CODES } from "../../src/node/video/errors.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { formatSrt, formatVtt } from "../../src/video/sidecar.js";
import { assertBrowserBundlePurity, collectModuleGraph } from "../helpers/bundle-graph.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_DIR = resolve(REPO_ROOT, "dist");
const TSC_BIN = resolve(REPO_ROOT, "node_modules/typescript/bin/tsc");
const DIST_VIDEO_BROWSER_URL = pathToFileURL(resolve(DIST_DIR, "video/index.js")).href;
const DIST_VIDEO_NODE_URL = pathToFileURL(resolve(DIST_DIR, "node/video/index.js")).href;

function resolveRelativeTs(fromFile: string, specifier: string): string | undefined {
  if (!specifier.startsWith(".")) {
    return undefined;
  }
  const raw = resolve(dirname(fromFile), specifier);
  const candidates = raw.endsWith(".js")
    ? [raw.slice(0, -3) + ".ts", raw.slice(0, -3) + ".d.ts"]
    : [raw, `${raw}.ts`, `${raw}.d.ts`];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return candidate;
    }
  }
  return undefined;
}

function findDirectedCycles(adjacency: ReadonlyMap<string, ReadonlySet<string>>): string[][] {
  let nextIndex = 0;
  const indexByNode = new Map<string, number>();
  const lowLinkByNode = new Map<string, number>();
  const onStack = new Set<string>();
  const stack: string[] = [];
  const cycles: string[][] = [];

  const strongConnect = (node: string): void => {
    const idx = nextIndex;
    nextIndex += 1;
    indexByNode.set(node, idx);
    lowLinkByNode.set(node, idx);
    stack.push(node);
    onStack.add(node);

    const neighbors = adjacency.get(node);
    if (neighbors !== undefined) {
      for (const next of neighbors) {
        if (!indexByNode.has(next)) {
          strongConnect(next);
          const curLow = lowLinkByNode.get(node) ?? idx;
          const nextLow = lowLinkByNode.get(next) ?? idx;
          if (nextLow < curLow) {
            lowLinkByNode.set(node, nextLow);
          }
        } else if (onStack.has(next)) {
          const curLow = lowLinkByNode.get(node) ?? idx;
          const nextIdx = indexByNode.get(next) ?? idx;
          if (nextIdx < curLow) {
            lowLinkByNode.set(node, nextIdx);
          }
        }
      }
    }

    if (lowLinkByNode.get(node) === indexByNode.get(node)) {
      const component: string[] = [];
      while (true) {
        const member = stack.pop();
        if (member === undefined) {
          break;
        }
        onStack.delete(member);
        component.push(member);
        if (member === node) {
          break;
        }
      }
      if (component.length > 1) {
        cycles.push(component.toSorted());
      } else if (component.length === 1) {
        const only = component[0];
        if (only !== undefined && adjacency.get(only)?.has(only) === true) {
          cycles.push([only]);
        }
      }
    }
  };

  for (const node of [...adjacency.keys()].toSorted()) {
    if (!indexByNode.has(node)) {
      strongConnect(node);
    }
  }

  return cycles;
}

function walkTsFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...walkTsFiles(full));
    } else if (entry.isFile() && entry.name.endsWith(".ts")) {
      out.push(full);
    }
  }
  return out;
}

let consumerDir = "";

interface NodeRunResult {
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}

function countExportedTypes(dts: string): readonly string[] {
  const names: string[] = [];
  for (const m of dts.matchAll(/export\s+type\s*\{([^}]+)\}/g)) {
    const body = m[1] ?? "";
    for (const rawItem of body.split(",")) {
      const trimmed = rawItem.trim();
      if (trimmed.length === 0) {
        continue;
      }
      const parts = trimmed.split(/\s+as\s+/);
      const exportedName = (parts[1] ?? parts[0] ?? "").trim();
      if (exportedName.length > 0) {
        names.push(exportedName);
      }
    }
  }
  return names.toSorted();
}

function runNodeScript(
  scriptName: string,
  source: string,
  nodeArgs: readonly string[] = [],
): Promise<NodeRunResult> {
  const scriptPath = join(consumerDir, scriptName);
  writeFileSync(scriptPath, source, "utf8");
  return new Promise<NodeRunResult>((resolveRun, rejectRun) => {
    const child = spawn(process.execPath, [...nodeArgs, scriptPath], {
      cwd: consumerDir,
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

function isTypeOnlyExportSymbol(sym: ts.Symbol): boolean {
  const decls = sym.declarations;
  if (decls === undefined || decls.length === 0) {
    return false;
  }
  return decls.every((decl) => {
    if (!ts.isExportSpecifier(decl)) {
      return false;
    }
    if (decl.isTypeOnly) {
      return true;
    }
    const namedExports = decl.parent;
    const exportDecl = namedExports.parent;
    return ts.isExportDeclaration(exportDecl) && exportDecl.isTypeOnly;
  });
}

function collectDeclaredValueExportsMap(
  dtsPaths: readonly string[],
): ReadonlyMap<string, readonly string[]> {
  const program = ts.createProgram(dtsPaths, {
    target: ts.ScriptTarget.ES2023,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
    lib: ["lib.es2023.d.ts", "lib.esnext.disposable.d.ts"],
    skipLibCheck: true,
    noEmit: true,
  });
  const checker = program.getTypeChecker();
  const result = new Map<string, readonly string[]>();

  for (const dtsPath of dtsPaths) {
    const sourceFile = program.getSourceFile(dtsPath);
    if (sourceFile === undefined) {
      throw new Error(`unable to load declaration file: ${dtsPath}`);
    }
    const moduleSymbol = checker.getSymbolAtLocation(sourceFile);
    if (moduleSymbol === undefined) {
      throw new Error(`unable to resolve module symbol: ${dtsPath}`);
    }
    const valueExports: string[] = [];
    for (const sym of checker.getExportsOfModule(moduleSymbol)) {
      if (isTypeOnlyExportSymbol(sym)) {
        continue;
      }
      const resolved =
        (sym.flags & ts.SymbolFlags.Alias) !== 0 ? checker.getAliasedSymbol(sym) : sym;
      if ((resolved.flags & ts.SymbolFlags.Value) !== 0) {
        valueExports.push(sym.getName());
      }
    }
    result.set(dtsPath, valueExports.toSorted());
  }

  return result;
}

beforeAll(() => {
  consumerDir = mkdtempSync(join(tmpdir(), "f10-video-exports-"));
  const nodeModulesDir = join(consumerDir, "node_modules");
  mkdirSync(nodeModulesDir, { recursive: true });
  symlinkSync(REPO_ROOT, join(nodeModulesDir, "f10-engine"), "dir");
});

afterAll(() => {
  if (consumerDir.length > 0) {
    rmSync(consumerDir, { recursive: true, force: true });
  }
});

describe('Scenario 9: "f10-engine/video" trimmed subpath exports, Node parity, and browser/root isolation', () => {
  it("resolves Node 'f10-engine/video' to dist/node/video/index.js with exact Object.is parity on all 10 browser-safe symbols, 6 Node symbols, frozen target namespace, zero internal leaks, and lazy WASM init", async () => {
    const nodeBarrelSrc = readFileSync(resolve(REPO_ROOT, "ts/src/node/video/index.ts"), "utf8");
    expect(nodeBarrelSrc).not.toMatch(/\bexport\s+\*/);

    const res = await runNodeScript(
      "check-node-video-export.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import * as pkgRoot from "f10-engine";`,
        `import * as pkgVideo from "f10-engine/video";`,
        `import * as distBrowserVideo from ${JSON.stringify(DIST_VIDEO_BROWSER_URL)};`,
        `import * as distNodeVideo from ${JSON.stringify(DIST_VIDEO_NODE_URL)};`,
        `assert.strictEqual(pkgRoot.isInitialized(), false);`,
        `const expectedBrowserKeys = [`,
        `  "VIDEO_AUDIT_DIAGNOSTIC_CODES",`,
        `  "VIDEO_PRESETS",`,
        `  "beat",`,
        `  "formatSrt",`,
        `  "formatVideoAuditText",`,
        `  "formatVtt",`,
        `  "isVideoAuditDiagnosticCode",`,
        `  "scene",`,
        `  "storyboard",`,
        `  "target",`,
        `];`,
        `const expectedNodeOnlyKeys = [`,
        `  "VIDEO_ERROR_CODES",`,
        `  "VideoError",`,
        `  "checkVideo",`,
        `  "isVideoError",`,
        `  "isVideoErrorCode",`,
        `  "renderVideo",`,
        `];`,
        `const browserKeys = Object.keys(distBrowserVideo).sort();`,
        `assert.deepStrictEqual(browserKeys, expectedBrowserKeys);`,
        `assert.strictEqual(browserKeys.length, 10, \`expected 10 browser-safe video exports, got \${browserKeys.length}\`);`,
        `const nodeKeys = Object.keys(distNodeVideo).sort();`,
        `const pkgKeys = Object.keys(pkgVideo).sort();`,
        `assert.deepStrictEqual(pkgKeys, nodeKeys);`,
        `assert.deepStrictEqual(nodeKeys, [...expectedBrowserKeys, ...expectedNodeOnlyKeys].sort());`,
        `assert.strictEqual(nodeKeys.length, 16, \`expected 10 browser + 6 Node video exports = 16, got \${nodeKeys.length}\`);`,
        `for (const key of browserKeys) {`,
        `  assert.strictEqual(Object.is(pkgVideo[key], distBrowserVideo[key]), true, \`Object.is mismatch for \${key}\`);`,
        `}`,
        `assert.strictEqual(Object.isFrozen(pkgVideo.target), true);`,
        `assert.strictEqual(Object.keys(pkgVideo.target).length, 30);`,
        `assert.strictEqual(typeof pkgVideo.target.span, "function");`,
        `assert.strictEqual(typeof pkgVideo.target.tableCell, "function");`,
        `assert.strictEqual(typeof pkgVideo.target.diagramAnchor, "function");`,
        `assert.strictEqual(typeof pkgVideo.target.svgElement, "function");`,
        `assert.strictEqual(typeof pkgVideo.target.sankeyPath, "function");`,
        `for (const removedExport of [`,
        `  "TEXT_FILL_DIAGNOSTIC_CODES",`,
        `  "isTextFillDiagnosticCode",`,
        `  "checkTextFills",`,
        `]) {`,
        `  assert.strictEqual(removedExport in distBrowserVideo, false, \`unexpected browser \${removedExport}\`);`,
        `  assert.strictEqual(removedExport in pkgVideo, false, \`unexpected node \${removedExport}\`);`,
        `  assert.strictEqual(removedExport in pkgRoot, false, \`leaked root \${removedExport}\`);`,
        `}`,
        `for (const trimmedOrInternal of [`,
        `  "DEFAULT_MORPH_DURATION_SEC",`,
        `  "DEFAULT_REVEAL_STAGGER_SEC",`,
        `  "DEFAULT_REVEAL_CHART_TIMING",`,
        `  "DEFAULT_ZOOM_PADDING_PT",`,
        `  "DEFAULT_ZOOM_MAX_ZOOM",`,
        `  "MAX_CAMERA_ZOOM",`,
        `  "DEFAULT_ZOOM_DURATION_SEC",`,
        `  "DEFAULT_MUSIC_VOLUME_DB",`,
        `  "DEFAULT_MUSIC_DUCK_DB",`,
        `  "DEFAULT_MUSIC_FADE_IN_SEC",`,
        `  "DEFAULT_MUSIC_FADE_OUT_SEC",`,
        `  "DEFAULT_MUSIC_LOOP",`,
        `  "DEFAULT_MUSIC_START_OFFSET_SEC",`,
        `  "DEFAULT_MUSIC_DUCK_ATTACK_SEC",`,
        `  "DEFAULT_MUSIC_DUCK_RELEASE_SEC",`,
        `  "DEFAULT_MUSIC_DUCK_HOLD_SEC",`,
        `  "MIN_ZOOM_SAFE_BAND_RATIO",`,
        `  "CAMERA_BOUNDS_EPS_PT",`,
        `  // Internalized browser runtime / timeline / audit / speech / flat target exports`,
        `  "openRasterSession",`,
        `  "RasterSession",`,
        `  "solveVideoTimeline",`,
        `  "auditVideoTimeline",`,
        `  "buildCaptionCheckRequest",`,
        `  "extractCaptionCues",`,
        `  "formatVideoAuditJson",`,
        `  "beatKey",`,
        `  "estimateSpeechDurationSec",`,
        `  "expandPronunciations",`,
        `  "resolveBeatSpeech",`,
        `  "resolveStoryboardSpeech",`,
        `  "nodeTarget",`,
        `  "barTarget",`,
        `  "chartRoleTarget",`,
        `  "sankeyNodeTarget",`,
        `  "diagramConnectorTarget",`,
        `  // Internalized Node pipeline stages`,
        `  "synthesizeBeat",`,
        `  "createDefaultTtsSynthesizer",`,
        `  "resolveStoryboardAudio",`,
        `  "masterNarrationAudio",`,
        `  "deriveDraftVideoConfig",`,
        `  "deriveDefaultVideoConfig",`,
        `  "selectReferencePageSize",`,
        `  "resolveOptionalVideoOption",`,
        `  "resolveDerivedVideoConfig",`,
        `  "checkVideoWithOverrides",`,
        `  // Internal Node video helpers`,
        `  "DEFAULT_TRIM_OPTIONS",`,
        `  "createSilenceWavPcm16",`,
        `  "encodeWavPcm16",`,
        `  "encodeWavFloat32",`,
        `  "parseWav",`,
        `  "parseWavHeader",`,
        `  "trimAndLevelWav",`,
        `  "wrapPcm16AsWav",`,
        `  "DEFAULT_ELEVENLABS_TTS_MODEL",`,
        `  "DEFAULT_OPENAI_BASE_URL",`,
        `  "DEFAULT_OPENAI_TTS_MODEL",`,
        `  "DEFAULT_TTS_MAX_RETRIES",`,
        `  "DEFAULT_TTS_RETRY_BASE_DELAY_MS",`,
        `  "DEFAULT_TTS_TIMEOUT_MS",`,
        `  "DEFAULT_TTS_CACHE_SUBDIR",`,
        `  "DEFAULT_TTS_CONCURRENCY",`,
        `  "TTS_CACHE_SCHEMA_VERSION",`,
        `  "computeTtsCacheKey",`,
        `  "DEFAULT_LOUDNESS_TARGET_LUFS",`,
        `  "DEFAULT_LRA_LU",`,
        `  "DEFAULT_MASTER_SAMPLE_RATE",`,
        `  "DEFAULT_TRUE_PEAK_DBTP",`,
        `  "assembleTimelineWav",`,
        `  "DEFAULT_MAX_IN_FLIGHT",`,
        `  "DEFAULT_RASTER_WORKERS",`,
        `  "BT709_VIDEO_FILTER",`,
        `  // Removed caption helper & internal helpers`,
        `  "resolveDefaultCaptionMode",`,
        `  "decodeTextFillCheckReport",`,
        `  "rehydrateVideoError",`,
        `  "normalizeStoryboardSpec",`,
        `  "normalizeStoryboardMusicSpec",`,
        `  "normalizeMusicOverrideOptions",`,
        `  "normalizeVoiceSpec",`,
        `  "validateVideoMusicOption",`,
        `  "resolveEffectiveMusicConfig",`,
        `  "assertMusicFileReadable",`,
        `  "writeFileAtomic",`,
        `  "resolveTrimProfile",`,
        `  "measureClipRmsDbfs",`,
        `  "validateTtsOptions",`,
        `  "validateResolveAudioOptionFields",`,
        `  "normalizeHttpBaseUrl",`,
        `  "resolvePrerecordedAudioPath",`,
        `  "resolveVideoOption",`,
        `  "validateThresholdsOption",`,
        `  "validateAuditThresholds",`,
        `  "validateSidecarOptions",`,
        `  "buildFfmpegMuxArgs",`,
        `  "openFfmpegMuxSession",`,
        `  "resolveWorkerUrl",`,
        `  "renderUnitsWithPool",`,
        `  "renderVideoInput",`,
        `  "snapshotFontSet",`,
        `  "snapshotImageAssets",`,
        `  "compileSpecJson",`,
        `]) {`,
        `  assert.strictEqual(trimmedOrInternal in pkgVideo, false, \`leaked \${trimmedOrInternal} in node/video\`);`,
        `  assert.strictEqual(trimmedOrInternal in distBrowserVideo, false, \`leaked \${trimmedOrInternal} in video\`);`,
        `}`,
        `// Importing f10-engine/video must NOT initialize WASM eagerly`,
        `assert.strictEqual(pkgRoot.isInitialized(), false);`,
      ].join("\n"),
    );

    expect(res.stderr).toBe("");
    expect(res.exitCode).toBe(0);

    // Verify built .d.ts type export counts (38 browser / 50 Node) and removed types stay absent (Scenario 8)
    const browserDts = readFileSync(resolve(DIST_DIR, "video/index.d.ts"), "utf8");
    const nodeDts = readFileSync(resolve(DIST_DIR, "node/video/index.d.ts"), "utf8");
    const browserTypes = countExportedTypes(browserDts);
    const nodeTypes = countExportedTypes(nodeDts);

    expect(browserTypes).toHaveLength(38);
    expect(nodeTypes).toHaveLength(50);
    for (const expectedType of [
      "RevealChartOrder",
      "TableSection",
      "EmphasisStyle",
      "EmphasisFillBlend",
      "SvgDrawFillMode",
      "SvgDrawOrder",
      "StoryboardMusicSpec",
    ]) {
      expect(browserTypes).toContain(expectedType);
      expect(nodeTypes).toContain(expectedType);
    }
    for (const expectedNodeType of [
      "AbortSignalLike",
      "LoadedBeatAudio",
      "ResolvedStoryboardAudio",
    ]) {
      expect(browserTypes).not.toContain(expectedNodeType);
      expect(nodeTypes).toContain(expectedNodeType);
    }
    for (const removedType of [
      "VoiceSpec",
      "ResolvedBeatSpeech",
      "FetchLike",
      "TtsSynthesizeOptions",
      "TtsSynthesizeRequest",
      "TtsSynthesizeResult",
      "TtsSynthesizer",
      "CachedBeatAudio",
      "TtsProgressEvent",
      "MusicOverrideOptions",
      "VideoMusicOption",
      "VideoConfigOverrides",
      "GrowBarsOrder",
      "CameraRect",
      "CameraSpec",
      "SpotlightCutout",
      "SpotlightSpec",
      "TextFillFit",
      "TextFillCheckReport",
      "StoryboardCaptionMode",
      "StoryboardCaptionsSpec",
      "SceneCaptionsSpec",
    ]) {
      expect(browserTypes).not.toContain(removedType);
      expect(nodeTypes).not.toContain(removedType);
    }
    for (const t of browserTypes) {
      expect(nodeTypes).toContain(t);
    }

    expect(VIDEO_ERROR_CODES).toEqual([
      "INVALID_WAV",
      "AUDIO_FILE_NOT_FOUND",
      "FFMPEG_NOT_FOUND",
      "FFMPEG_FAILED",
      "WORKER_FAILED",
      "VIDEO_ABORTED",
      "VIDEO_RENDER_BLOCKED",
    ]);
  });

  it("resolves --conditions=browser 'f10-engine/video' to browser-safe dist/video/index.js with zero node:* leaks", async () => {
    const res = await runNodeScript(
      "check-browser-video-export.mjs",
      [
        `import assert from "node:assert/strict";`,
        `import * as pkgBrowserVideo from "f10-engine/video";`,
        `import * as distBrowserVideo from ${JSON.stringify(DIST_VIDEO_BROWSER_URL)};`,
        `assert.deepStrictEqual(Object.keys(pkgBrowserVideo).sort(), Object.keys(distBrowserVideo).sort());`,
        `for (const key of Object.keys(distBrowserVideo)) {`,
        `  assert.strictEqual(Object.is(pkgBrowserVideo[key], distBrowserVideo[key]), true, \`mismatch \${key}\`);`,
        `}`,
        `assert.strictEqual("checkVideo" in pkgBrowserVideo, false);`,
        `assert.strictEqual("masterNarrationAudio" in pkgBrowserVideo, false);`,
        `assert.strictEqual("renderVideo" in pkgBrowserVideo, false);`,
        `assert.strictEqual("BT709_VIDEO_FILTER" in pkgBrowserVideo, false);`,
        `assert.strictEqual("deriveDraftVideoConfig" in pkgBrowserVideo, false);`,
      ].join("\n"),
      ["--conditions=browser"],
    );

    expect(res.stderr).toBe("");
    expect(res.exitCode).toBe(0);

    // Symmetrical AST-based browser bundle purity verification on both dist/video/index.js and dist/index.js
    const browserVideoGraph = assertBrowserBundlePurity(
      resolve(DIST_DIR, "video/index.js"),
      DIST_DIR,
    );
    for (const droppedFile of [
      "/video/audit.js",
      "/video/runtime.js",
      "/video/resolver/",
      "/video/timeline/",
    ]) {
      expect(
        browserVideoGraph.files.some((f) => f.includes(droppedFile)),
        `dist/video/index.js unexpectedly imported ${droppedFile}`,
      ).toBe(false);
    }
    const rootBrowserGraph = assertBrowserBundlePurity(resolve(DIST_DIR, "index.js"), DIST_DIR);

    // Verify dist/node/video/check.js (all edges) and dist/node/bin.js (static edges) stay FFmpeg-free, worker-free, and TTS/cache-free
    expect(existsSync(resolve(DIST_DIR, "node/video/tts.js"))).toBe(false);
    expect(existsSync(resolve(DIST_DIR, "node/video/cache.js"))).toBe(false);
    expect(existsSync(resolve(DIST_DIR, "video/pronunciation.js"))).toBe(false);
    const forbiddenStaticBasenames = [
      "/audio.js",
      "/ffmpeg.js",
      "/mux.js",
      "/pool.js",
      "/worker.js",
      "/worker-protocol.js",
      "/render.js",
      "/tts.js",
      "/cache.js",
    ];
    const forbiddenBuiltins = ["node:child_process", "node:worker_threads"];

    const checkGraph = collectModuleGraph(
      resolve(DIST_DIR, "node/video/check.js"),
      DIST_DIR,
      "all",
    );
    expect(checkGraph.computedDynamicImports).toEqual([]);
    for (const basename of forbiddenStaticBasenames) {
      expect(
        checkGraph.files.some((f) => f.endsWith(basename)),
        `check.js leaked ${basename}`,
      ).toBe(false);
    }
    for (const builtin of forbiddenBuiltins) {
      expect(checkGraph.specifiers).not.toContain(builtin);
    }

    const binGraph = collectModuleGraph(resolve(DIST_DIR, "node/bin.js"), DIST_DIR, "static");
    for (const basename of forbiddenStaticBasenames) {
      expect(
        binGraph.files.some((f) => f.endsWith(basename)),
        `bin.js leaked ${basename}`,
      ).toBe(false);
    }
    for (const builtin of forbiddenBuiltins) {
      expect(binGraph.specifiers).not.toContain(builtin);
    }

    // Root entrypoints & error code counts remain clean and video-free
    const rootNodeGraph = collectModuleGraph(resolve(DIST_DIR, "node/root.js"), DIST_DIR, "all");
    expect(rootBrowserGraph.computedDynamicImports).toEqual([]);
    expect(rootNodeGraph.computedDynamicImports).toEqual([]);
    expect(rootBrowserGraph.files.some((f) => f.includes("/video/"))).toBe(false);
    expect(rootNodeGraph.files.some((f) => f.includes("/video/"))).toBe(false);
    expect(CORE_ERROR_CODES).toHaveLength(43);
    expect(ERROR_CODES).toHaveLength(47);
  }, 15_000);

  it("enforces 1:1 .d.ts/.js value-export parity across every package.json exports condition (Option B)", async () => {
    const rawPkg: unknown = JSON.parse(readFileSync(resolve(REPO_ROOT, "package.json"), "utf8"));
    expect(typeof rawPkg === "object" && rawPkg !== null).toBe(true);
    if (typeof rawPkg !== "object" || rawPkg === null) {
      return;
    }
    const exportsField: unknown = Reflect.get(rawPkg, "exports");
    expect(typeof exportsField === "object" && exportsField !== null).toBe(true);
    if (typeof exportsField !== "object" || exportsField === null) {
      return;
    }

    const videoExports: unknown = Reflect.get(exportsField, "./video");
    expect(typeof videoExports === "object" && videoExports !== null).toBe(true);
    if (typeof videoExports === "object" && videoExports !== null) {
      expect(Reflect.get(videoExports, "default")).toEqual({
        types: "./dist/node/video/index.d.ts",
        import: "./dist/node/video/index.js",
        default: "./dist/node/video/index.js",
      });
    }

    const pairs: { readonly label: string; readonly types: string; readonly js: string }[] = [];
    const collectConditionPairs = (prefix: string, node: unknown): void => {
      if (typeof node !== "object" || node === null) {
        return;
      }
      const typesVal: unknown = Reflect.get(node, "types");
      const importVal: unknown = Reflect.get(node, "import");
      const defaultVal: unknown = Reflect.get(node, "default");
      if (typeof typesVal === "string") {
        if (typeof importVal === "string") {
          pairs.push({ label: `${prefix}.import`, types: typesVal, js: importVal });
        }
        if (typeof defaultVal === "string") {
          pairs.push({ label: `${prefix}.default`, types: typesVal, js: defaultVal });
        }
        return;
      }
      for (const [cond, child] of Object.entries(node)) {
        collectConditionPairs(`${prefix}.${cond}`, child);
      }
    };

    for (const [subpath, entry] of Object.entries(exportsField)) {
      collectConditionPairs(subpath, entry);
    }
    expect(pairs.length).toBeGreaterThanOrEqual(7);

    const uniqueDtsPaths = [...new Set(pairs.map((pair) => resolve(REPO_ROOT, pair.types)))];
    for (const pair of pairs) {
      const absDts = resolve(REPO_ROOT, pair.types);
      const absJs = resolve(REPO_ROOT, pair.js);
      expect(existsSync(absDts), `missing types file for ${pair.label}: ${pair.types}`).toBe(true);
      expect(existsSync(absJs), `missing JS file for ${pair.label}: ${pair.js}`).toBe(true);
    }

    const dtsExportsByPath = collectDeclaredValueExportsMap(uniqueDtsPaths);
    const jsCache = new Map<string, readonly string[]>();

    for (const pair of pairs) {
      const absDts = resolve(REPO_ROOT, pair.types);
      const absJs = resolve(REPO_ROOT, pair.js);
      const declared = dtsExportsByPath.get(absDts);
      expect(declared, `missing parsed exports for ${pair.types}`).toBeDefined();

      let runtime = jsCache.get(absJs);
      if (runtime === undefined) {
        const mod: unknown = await import(pathToFileURL(absJs).href);
        expect(typeof mod === "object" && mod !== null).toBe(true);
        runtime = typeof mod === "object" && mod !== null ? Object.keys(mod).toSorted() : [];
        jsCache.set(absJs, runtime);
      }
      expect(declared, `value-export parity mismatch for ${pair.label}`).toEqual(runtime);
    }

    // Confirm exact runtime export counts across all three public surfaces.
    expect(jsCache.get(resolve(REPO_ROOT, "dist/index.js"))).toHaveLength(149);
    expect(jsCache.get(resolve(REPO_ROOT, "dist/node/root.js"))).toHaveLength(149);
    expect(jsCache.get(resolve(REPO_ROOT, "dist/node/index.js"))).toHaveLength(11);
    expect(jsCache.get(resolve(REPO_ROOT, "dist/video/index.js"))).toHaveLength(10);
    expect(jsCache.get(resolve(REPO_ROOT, "dist/node/video/index.js"))).toHaveLength(16);
  }, 30_000);

  it("isolates browser 'f10-engine/video' declarations to strictly the 8 pure .d.ts files under NodeNext customConditions:['browser']", () => {
    const checkDir = join(consumerDir, "browser-video-tsc-check");
    mkdirSync(checkDir, { recursive: true });
    const tsconfigPath = join(checkDir, "tsconfig.json");
    const entryPath = join(checkDir, "check.ts");

    writeFileSync(
      tsconfigPath,
      JSON.stringify(
        {
          compilerOptions: {
            target: "ES2023",
            module: "NodeNext",
            moduleResolution: "NodeNext",
            customConditions: ["browser"],
            lib: ["ES2023"],
            types: [],
            strict: true,
            skipLibCheck: false,
            noEmit: true,
          },
          files: ["check.ts"],
        },
        null,
        2,
      ),
      "utf8",
    );

    writeFileSync(
      entryPath,
      [
        `import {`,
        `  VIDEO_AUDIT_DIAGNOSTIC_CODES,`,
        `  VIDEO_PRESETS,`,
        `  beat,`,
        `  formatSrt,`,
        `  formatVideoAuditText,`,
        `  formatVtt,`,
        `  isVideoAuditDiagnosticCode,`,
        `  scene,`,
        `  storyboard,`,
        `  target,`,
        `} from "f10-engine/video";`,
        `import type {`,
        `  ActionSpec,`,
        `  BeatInput,`,
        `  CaptionCue,`,
        `  ChartPart,`,
        `  ChartRole,`,
        `  EmphasisFillBlend,`,
        `  EmphasisStyle,`,
        `  SceneInput,`,
        `  SceneTransitionInput,`,
        `  SlideDirection,`,
        `  StoryboardInput,`,
        `  StoryboardSpec,`,
        `  SvgDrawFillMode,`,
        `  SvgDrawOrder,`,
        `  TableSection,`,
        `  TargetSelector,`,
        `  VideoAuditReport,`,
        `  VideoConfig,`,
        `} from "f10-engine/video";`,
        ``,
        `const role: ChartRole = "data";`,
        `const part: ChartPart = "shape";`,
        `const section: TableSection = "body";`,
        `const style: EmphasisStyle = "wash";`,
        `const blend: EmphasisFillBlend = "auto";`,
        `const fillMode: SvgDrawFillMode = "fade";`,
        `const order: SvgDrawOrder = "parallel";`,
        `const dir: SlideDirection = "left";`,
        `const sel: TargetSelector = target.chartRole("c1", role);`,
        `const act: ActionSpec = { effect: "emphasisBox", target: sel, style, fillBlend: blend };`,
        `const b: BeatInput = beat({ id: "b0", durationSec: 1, actions: [act] });`,
        `const tr: SceneTransitionInput = { type: "slide", direction: dir };`,
        `const sc: SceneInput = scene({ pageId: "p1", transition: tr, beats: [b] });`,
        `const sbInput: StoryboardInput = { video: VIDEO_PRESETS["1080p"], scenes: [sc] };`,
        `const sb: StoryboardSpec = storyboard(sbInput);`,
        `const cfg: VideoConfig = VIDEO_PRESETS["1080p"];`,
        `const cues: readonly CaptionCue[] = [{ index: 1, sceneIndex: 0, beatIndex: 0, startSec: 0, endSec: 1, text: "hi" }];`,
        `const report: VideoAuditReport = { hasErrors: false, errorCount: 0, warningCount: 0, video: cfg, scenes: [], unreferencedTargets: [], diagnostics: [] };`,
        `export const summary = {`,
        `  part,`,
        `  section,`,
        `  fillMode,`,
        `  order,`,
        `  sb,`,
        `  srt: formatSrt(cues),`,
        `  vtt: formatVtt(cues),`,
        `  audit: formatVideoAuditText(report),`,
        `  hasCode: isVideoAuditDiagnosticCode(VIDEO_AUDIT_DIAGNOSTIC_CODES[0]),`,
        `};`,
      ].join("\n"),
      "utf8",
    );

    const tscRes = spawnSync(process.execPath, [TSC_BIN, "-p", tsconfigPath, "--listFiles"], {
      cwd: checkDir,
      encoding: "utf8",
    });
    expect(tscRes.stderr).toBe("");
    expect(tscRes.status, tscRes.stdout).toBe(0);

    const listedFiles = tscRes.stdout
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line.length > 0);
    expect(listedFiles.some((f) => f.endsWith("lib.esnext.disposable.d.ts"))).toBe(false);

    const realRepoRoot = realpathSync(REPO_ROOT);
    const f10Files = listedFiles
      .map((file) => {
        try {
          return realpathSync(file);
        } catch {
          return resolve(file);
        }
      })
      .filter((file) => file.startsWith(`${realRepoRoot}${sep}`))
      .map((file) => relative(realRepoRoot, file).split(sep).join("/"))
      .filter((rel) => !rel.startsWith("node_modules/"))
      .toSorted();

    expect(f10Files).toEqual([
      "dist/audit.d.ts",
      "dist/diagnostics.d.ts",
      "dist/spec.d.ts",
      "dist/video/audit-format.d.ts",
      "dist/video/builders.d.ts",
      "dist/video/index.d.ts",
      "dist/video/sidecar.d.ts",
      "dist/video/spec.d.ts",
    ]);
  }, 30_000);

  it("passes tricky clean JS syntax and rejects every synthetic leak class in bundle-graph purity helper", () => {
    const synthDir = mkdtempSync(join(tmpdir(), "f10-bundle-graph-synth-"));
    try {
      mkdirSync(join(synthDir, "node"), { recursive: true });
      writeFileSync(join(synthDir, "node/wasm.js"), "export const wasm = 1;\n", "utf8");

      // 1. collectModuleGraph ignores comments, string/template literals, import.meta.url, and obj.import("node:fs").
      const graphSyntaxFile = join(synthDir, "graph-tricky.js");
      writeFileSync(
        graphSyntaxFile,
        [
          `// import("node:fs")`,
          `/* \`node:*\` */`,
          `export const url = import.meta.url;`,
          `export const lit1 = "import('node:fs')";`,
          "export const lit2 = `import('node:fs')`;",
          `export function callMethod(obj) { return obj.import("node:fs"); }`,
        ].join("\n"),
        "utf8",
      );
      const graphRes = collectModuleGraph(graphSyntaxFile, synthDir, "all");
      expect(graphRes.specifiers).toEqual([]);
      expect(graphRes.computedDynamicImports).toEqual([]);

      // 2. assertBrowserBundlePurity passes tricky clean syntax without false positives.
      const cleanHelper = join(synthDir, "clean-helper.js");
      writeFileSync(cleanHelper, "export const helper = 42;\n", "utf8");
      const cleanEntry = join(synthDir, "clean-entry.js");
      writeFileSync(
        cleanEntry,
        [
          `// import("node:fs")`,
          `/* \`node:*\` */`,
          `import { helper } from "./clean-helper.js";`,
          `export const meta = import.meta.url;`,
          `export const s1 = "import('node:fs')";`,
          "export const s2 = `import('node:fs')`;",
          `export function invoke(obj) { return obj.import("./clean-helper.js") + helper; }`,
        ].join("\n"),
        "utf8",
      );
      const cleanGraph = assertBrowserBundlePurity(cleanEntry, synthDir);
      expect(cleanGraph.files).toEqual([cleanEntry, cleanHelper].toSorted());

      // 3. assertBrowserBundlePurity fails on every negative-case leak class.
      const leakCases: readonly {
        readonly name: string;
        readonly code: string;
        readonly pattern: RegExp;
      }[] = [
        {
          name: "multiline-dynamic-node-import",
          code: 'export async function f() { return import(\n  "node:fs"\n); }\n',
          pattern: /node:fs/,
        },
        {
          name: "multiline-dynamic-import-with-attributes",
          code: 'export async function f() { return import(\n  "node:fs",\n  { with: { type: "json" } }\n); }\n',
          pattern: /node:fs/,
        },
        {
          name: "template-literal-dynamic-node-dir",
          code: "export async function f() { return import(`./node/wasm.js`); }\n",
          pattern: /node\/wasm\.js/,
        },
        {
          name: "computed-dynamic-import",
          code: "export async function f(getSpec) { return import(getSpec()); }\n",
          pattern: /computed dynamic import/,
        },
        {
          name: "template-expression-dynamic-import",
          code: "export async function f(name) { return import(`./node/${name}.js`); }\n",
          pattern: /computed dynamic import/,
        },
        {
          name: "buffer-global",
          code: 'export const b = Buffer.from("x");\n',
          pattern: /Buffer/,
        },
        {
          name: "process-global",
          code: "export const env = process.env;\n",
          pattern: /process/,
        },
        {
          name: "direct-require-call",
          code: 'export const p = require("node:path");\n',
          pattern: /require\(\)/,
        },
        {
          name: "member-require-call",
          code: 'export function f(mod) { return mod.require("safe"); }\n',
          pattern: /require\(\)/,
        },
        {
          name: "node-string-literal",
          code: 'export const spec = "node:fs";\n',
          pattern: /node:fs/,
        },
        {
          name: "node-dir-string-literal",
          code: 'export const p = "./node/wasm.js";\n',
          pattern: /node\/wasm\.js/,
        },
      ];

      for (const leak of leakCases) {
        const leakFile = join(synthDir, `${leak.name}.js`);
        writeFileSync(leakFile, leak.code, "utf8");
        expect(
          () => assertBrowserBundlePurity(leakFile, synthDir),
          `expected purity failure for ${leak.name}`,
        ).toThrow(leak.pattern);
      }
    } finally {
      rmSync(synthDir, { recursive: true, force: true });
    }
  });

  it("validates checkVideo ownership, option/DSL rejections, symmetric preflight gating, music readability, and VIDEO_ABORTED", async () => {
    const doc = document({
      defaultTheme: "base",
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        base: theme({
          colors: { bg: "#FFFFFF", ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 16, weight: 400, leading: 20, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      pages: [
        page({
          id: "slide1",
          size: { width: 960, height: 540 },
          root: box({
            id: "hero",
            width: 400,
            height: 100,
            child: text("body", "Hello"),
          }),
        }),
      ],
    });

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Hello world.",
              durationSec: 1.5,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });

    // Removed CheckVideoOptions fields and invalid thresholds fail fast with F10Error("INVALID_VALUE")
    for (const badOpts of [
      { cacheDir: ".cache" },
      { offline: true },
      { estimate: true },
      { concurrency: 2 },
      { trim: true },
      { trimPrerecorded: false },
      { synthesizer: {} },
      { ttsOptions: {} },
      { onProgress: () => undefined },
      { thresholds: { warnUnreferencedTargets: "yes" } },
      { thresholds: { warnUnreferencedTargets: 1 } },
      { video: "1080p" },
      { video: { widthPx: 1920, heightPx: 1080, fps: 30 } },
      { music: false },
      { music: { file: "bed.mp3" } },
      { music: { volumeDb: -18 } },
    ]) {
      await expect(async () => {
        await Reflect.apply(checkVideo, undefined, [doc, sb, badOpts]);
      }).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    }

    // Scenario 1 & 2: removed DSL keys (`voice`, `pronunciations`, `say`, `captions`) and mutually exclusive `audioFile` + `durationSec` fail fast on checkVideo
    for (const badRawSb of [
      { voice: { provider: "openai", voiceId: "alloy" }, scenes: sb.scenes },
      { pronunciations: { FY26E: "fiscal year twenty-six" }, scenes: sb.scenes },
      { captions: { mode: "sidecar" }, scenes: sb.scenes },
      {
        scenes: [
          {
            pageId: "slide1",
            beats: [{ id: "b0", caption: "Hi", say: "Hi", durationSec: 1.0 }],
          },
        ],
      },
      {
        scenes: [
          {
            pageId: "slide1",
            beats: [{ id: "b0", audioFile: "a.wav", durationSec: 1.0 }],
          },
        ],
      },
      {
        defaults: { morphDurationSec: 0.6 },
        scenes: sb.scenes,
      },
      {
        scenes: [
          {
            pageId: "slide1",
            transition: { type: "morph", direction: "left" },
            beats: [{ id: "b0", durationSec: 1.0 }],
          },
        ],
      },
      {
        scenes: [
          {
            pageId: "slide1",
            transition: { type: "morph", durationSec: 0 },
            beats: [{ id: "b0", durationSec: 1.0 }],
          },
        ],
      },
      {
        scenes: [
          {
            pageId: "slide1",
            transition: { type: "morph", exclude: ["hero"], pairs: [{ from: "hero", to: "hero" }] },
            beats: [{ id: "b0", durationSec: 1.0 }],
          },
        ],
      },
      {
        scenes: [
          {
            pageId: "slide1",
            transition: { type: "morph", pairs: [{ from: "hero", to: "hero", extra: 1 }] },
            beats: [{ id: "b0", durationSec: 1.0 }],
          },
        ],
      },
    ]) {
      await expect(async () => {
        await Reflect.apply(checkVideo, undefined, [doc, badRawSb]);
      }).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    }

    // Opt-in UNREFERENCED_TARGET policy on public checkVideo
    const docWithUnused = document({
      defaultTheme: "base",
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        base: theme({
          colors: { bg: "#FFFFFF", ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 16, weight: 400, leading: 20, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      pages: [
        page({
          id: "slide1",
          size: { width: 960, height: 540 },
          root: box({
            id: "hero",
            width: 400,
            height: 100,
            child: box({
              id: "unused-note",
              width: 200,
              height: 60,
              child: text("body", "Hello"),
            }),
          }),
        }),
      ],
    });

    const defaultUnrefRes = await checkVideo(docWithUnused, sb);
    expect(defaultUnrefRes.hasErrors).toBe(false);
    expect(defaultUnrefRes.videoReport.unreferencedTargets).toEqual([
      { pageId: "slide1", nodeId: "unused-note" },
    ]);
    expect(defaultUnrefRes.videoReport.warningCount).toBe(0);
    expect(
      defaultUnrefRes.videoReport.diagnostics.some((d) => d.code === "UNREFERENCED_TARGET"),
    ).toBe(false);

    const optInUnrefRes = await checkVideo(docWithUnused, sb, {
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(optInUnrefRes.hasErrors).toBe(false);
    expect(optInUnrefRes.videoReport.unreferencedTargets).toEqual([
      { pageId: "slide1", nodeId: "unused-note" },
    ]);
    expect(optInUnrefRes.videoReport.warningCount).toBe(1);
    expect(
      optInUnrefRes.videoReport.diagnostics.filter((d) => d.code === "UNREFERENCED_TARGET"),
    ).toEqual([
      expect.objectContaining({
        code: "UNREFERENCED_TARGET",
        severity: "warning",
        pageId: "slide1",
        target: "unused-note",
      }),
    ]);

    // Caller-owned CompiledDocument rejects fonts/images and is NOT disposed
    const compiled = compile(doc);
    const fonts = FontSet.withBundledLatin();
    const images = new ImageAssets();
    try {
      await expect(checkVideo(compiled, sb, { fonts })).rejects.toMatchObject({
        name: "F10Error",
        code: "INVALID_VALUE",
      });
      expect(compiled.summary().pageCount).toBe(1);

      await expect(checkVideo(compiled, sb, { images })).rejects.toMatchObject({
        name: "F10Error",
        code: "INVALID_VALUE",
      });
      expect(compiled.summary().pageCount).toBe(1);

      const sbWithPreset = storyboard({
        ...sb,
        video: "1080p",
      });
      const res = await checkVideo(compiled, sbWithPreset);
      expect(res.hasErrors).toBe(false);
      expect(res.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });
      expect(Object.hasOwn(res, "durationSource")).toBe(false);
      expect(res.audio?.stats).toEqual({ totalBeats: 1, audioBeats: 0, silentBeats: 1 });
      expect(Object.hasOwn(res, "captionReport")).toBe(false);
      expect(res.captionCues).toHaveLength(1);
      expect(formatSrt(res.captionCues ?? [])).toContain("Hello world.");
      expect(formatVtt(res.captionCues ?? [])).toContain("Hello world.");
      // Caller-owned CompiledDocument must still be live after checkVideo
      expect(compiled.summary().pageCount).toBe(1);
    } finally {
      images.dispose();
      fonts.dispose();
      compiled.dispose();
    }

    // Scenario 6: spatial/static errors skip BOTH missing music and missing beat audioFile, omitting audio & musicPath
    const blockedSb = storyboard({
      music: { file: "missing-bed.mp3" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Blocked by unknown target.",
              audioFile: "missing-clip.wav",
              actions: [{ effect: "reveal", target: target.node("does-not-exist") }],
            }),
          ],
        }),
      ],
    });
    const blockedRes = await checkVideo(doc, blockedSb);
    expect(blockedRes.hasErrors).toBe(true);
    expect(Object.hasOwn(blockedRes, "audio")).toBe(false);
    expect(Object.hasOwn(blockedRes, "musicPath")).toBe(false);
    expect(blockedRes.videoReport.diagnostics.some((d) => d.code === "UNKNOWN_TARGET")).toBe(true);
    expect(blockedRes.videoReport.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(
      false,
    );

    // storyboard.music AUDIO_FILE_NOT_FOUND and FFmpeg-free readability check
    const musicDir = mkdtempSync(join(tmpdir(), "f10-check-music-"));
    try {
      const dummyMp3 = join(musicDir, "bed.mp3");
      writeFileSync(dummyMp3, new Uint8Array([0x49, 0x44, 0x33, 0x03, 0x00]), undefined);

      const sbWithMissingMusic = storyboard({
        music: { file: "missing.mp3", duckDb: -12 },
        scenes: [
          scene({
            pageId: "slide1",
            beats: [
              beat({
                id: "b0",
                caption: "Hello world.",
                durationSec: 1.5,
                actions: [{ effect: "reveal", target: target.node("hero") }],
              }),
            ],
          }),
        ],
      });

      await expect(
        checkVideo(doc, sbWithMissingMusic, { baseDir: musicDir }),
      ).rejects.toMatchObject({ name: "VideoError", code: "AUDIO_FILE_NOT_FOUND" });

      // Existing readable .mp3 passes FFmpeg-free checkVideo and populates musicPath
      const sbWithReadableMusic = storyboard({
        music: { file: "bed.mp3", volumeDb: -18, duckDb: -12 },
        scenes: sbWithMissingMusic.scenes,
      });
      const okMusicRes = await checkVideo(doc, sbWithReadableMusic, {
        baseDir: musicDir,
      });
      expect(okMusicRes.hasErrors).toBe(false);
      expect(okMusicRes.musicPath).toBe(dummyMp3);

      // Directory path in storyboard.music.file rejected as AUDIO_FILE_NOT_FOUND
      const sbWithDirMusic = storyboard({
        music: { file: "." },
        scenes: sbWithReadableMusic.scenes,
      });
      await expect(checkVideo(doc, sbWithDirMusic, { baseDir: musicDir })).rejects.toMatchObject({
        name: "VideoError",
        code: "AUDIO_FILE_NOT_FOUND",
      });
    } finally {
      rmSync(musicDir, { recursive: true, force: true });
    }

    // Non-instance fonts/images on checkVideo and non-CompiledDocument on openRasterSession throw F10Error
    const { openRasterSession } = await import("../../src/video/runtime.js");
    expect(() => {
      Reflect.apply(openRasterSession, undefined, [{}]);
    }).toThrow(F10Error);
    await expect(
      Reflect.apply(checkVideo, undefined, [doc, sb, { fonts: {} }]),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    await expect(
      Reflect.apply(checkVideo, undefined, [doc, sb, { images: {} }]),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // Scenario 7: Pre-aborted signal on checkVideo rejects with VideoError("VIDEO_ABORTED")
    const aborted = new AbortController();
    aborted.abort(new Error("cancelled"));
    await expect(checkVideo(doc, sb, { signal: aborted.signal })).rejects.toMatchObject({
      name: "VideoError",
      code: "VIDEO_ABORTED",
    });

    // Bogus non-AbortSignal objects matching structural AbortSignalLike still fail fast with F10Error("INVALID_VALUE")
    for (const bogusSignal of [
      { aborted: true },
      {
        aborted: false,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
      },
    ]) {
      await expect(
        Reflect.apply(checkVideo, undefined, [doc, sb, { signal: bogusSignal }]),
      ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    }

    expect(Object.isFrozen(VIDEO_ERROR_CODES)).toBe(true);
  });

  it("enforces zero circular module dependencies across all ts/src/**/*.ts via Tarjan SCC (value-only and value+type)", () => {
    const srcRoot = resolve(REPO_ROOT, "ts/src");

    // Falsifiability check: synthetic 2-node cycle and self-loop must be detected.
    const syntheticCycles = findDirectedCycles(
      new Map<string, ReadonlySet<string>>([
        ["a", new Set(["b"])],
        ["b", new Set(["a"])],
        ["c", new Set(["c"])],
        ["d", new Set(["a"])],
      ]),
    );
    expect(syntheticCycles).toEqual([["a", "b"], ["c"]]);

    const files = walkTsFiles(srcRoot).toSorted();
    expect(files.length).toBeGreaterThan(20);

    const valueEdges = new Map<string, Set<string>>();
    const allEdges = new Map<string, Set<string>>();
    for (const file of files) {
      valueEdges.set(file, new Set());
      allEdges.set(file, new Set());
    }

    for (const file of files) {
      const source = readFileSync(file, "utf8");
      const sf = ts.createSourceFile(file, source, ts.ScriptTarget.ESNext, false, ts.ScriptKind.TS);
      const valSet = valueEdges.get(file);
      const allSet = allEdges.get(file);
      if (valSet === undefined || allSet === undefined) {
        continue;
      }

      const record = (spec: string, isTypeOnly: boolean): void => {
        const targetFile = resolveRelativeTs(file, spec);
        if (targetFile === undefined) {
          return;
        }
        allSet.add(targetFile);
        if (!isTypeOnly) {
          valSet.add(targetFile);
        }
      };

      const visit = (node: ts.Node): void => {
        if (ts.isImportDeclaration(node) && ts.isStringLiteralLike(node.moduleSpecifier)) {
          const clause = node.importClause;
          const isTypeOnly =
            clause !== undefined &&
            (clause.isTypeOnly ||
              (clause.name === undefined &&
                clause.namedBindings !== undefined &&
                ts.isNamedImports(clause.namedBindings) &&
                clause.namedBindings.elements.length > 0 &&
                clause.namedBindings.elements.every((el) => el.isTypeOnly)));
          record(node.moduleSpecifier.text, isTypeOnly);
        } else if (
          ts.isExportDeclaration(node) &&
          node.moduleSpecifier !== undefined &&
          ts.isStringLiteralLike(node.moduleSpecifier)
        ) {
          const isTypeOnly =
            node.isTypeOnly ||
            (node.exportClause !== undefined &&
              ts.isNamedExports(node.exportClause) &&
              node.exportClause.elements.length > 0 &&
              node.exportClause.elements.every((el) => el.isTypeOnly));
          record(node.moduleSpecifier.text, isTypeOnly);
        } else if (
          ts.isCallExpression(node) &&
          node.expression.kind === ts.SyntaxKind.ImportKeyword
        ) {
          const arg = node.arguments[0];
          if (arg !== undefined && ts.isStringLiteralLike(arg)) {
            record(arg.text, false);
          }
        } else if (
          ts.isImportTypeNode(node) &&
          ts.isLiteralTypeNode(node.argument) &&
          ts.isStringLiteralLike(node.argument.literal)
        ) {
          record(node.argument.literal.text, true);
        }
        ts.forEachChild(node, visit);
      };

      visit(sf);
    }

    const toRelCycles = (cycles: readonly (readonly string[])[]): string[][] =>
      cycles.map((cycle) => cycle.map((f) => relative(REPO_ROOT, f).split(sep).join("/")));

    expect(toRelCycles(findDirectedCycles(valueEdges))).toEqual([]);
    expect(toRelCycles(findDirectedCycles(allEdges))).toEqual([]);
  });

  it("compiles Node 'f10-engine/video' consumer and all dist/node/video/*.d.ts cleanly under isolated ES2023 types:[] skipLibCheck:false, and keeps native AbortController.signal assignable under both @types/node and DOM lib", () => {
    const realRepoRoot = realpathSync(REPO_ROOT);

    // 1. Isolated ES2023 consumer importing Node "f10-engine/video" (no @types/node, no DOM lib)
    const nodeCheckDir = join(consumerDir, "node-video-tsc-isolated");
    mkdirSync(nodeCheckDir, { recursive: true });
    const nodeTsconfigPath = join(nodeCheckDir, "tsconfig.json");
    const nodeEntryPath = join(nodeCheckDir, "check.ts");

    writeFileSync(
      nodeTsconfigPath,
      JSON.stringify(
        {
          compilerOptions: {
            target: "ES2023",
            module: "NodeNext",
            moduleResolution: "NodeNext",
            lib: ["ES2023"],
            types: [],
            strict: true,
            skipLibCheck: false,
            noEmit: true,
          },
          files: ["check.ts"],
        },
        null,
        2,
      ),
      "utf8",
    );

    writeFileSync(
      nodeEntryPath,
      [
        `import { VideoError, checkVideo, renderVideo } from "f10-engine/video";`,
        `import type {`,
        `  AbortSignalLike,`,
        `  CheckVideoOptions,`,
        `  RenderVideoOptions,`,
        `} from "f10-engine/video";`,
        ``,
        `export function acceptsStructuralSignal(signal: AbortSignalLike): {`,
        `  readonly checkOpts: CheckVideoOptions;`,
        `  readonly renderOpts: RenderVideoOptions;`,
        `  readonly err: VideoError;`,
        `  readonly fns: readonly [typeof checkVideo, typeof renderVideo];`,
        `} {`,
        `  return {`,
        `    checkOpts: { signal },`,
        `    renderOpts: { outputPath: "out.mp4", signal },`,
        `    err: new VideoError("VIDEO_ABORTED", "cancelled"),`,
        `    fns: [checkVideo, renderVideo],`,
        `  };`,
        `}`,
      ].join("\n"),
      "utf8",
    );

    const nodeTscRes = spawnSync(
      process.execPath,
      [TSC_BIN, "-p", nodeTsconfigPath, "--listFiles"],
      {
        cwd: nodeCheckDir,
        encoding: "utf8",
      },
    );
    expect(nodeTscRes.stderr).toBe("");
    expect(nodeTscRes.status, nodeTscRes.stdout).toBe(0);

    const listedNodeFiles = nodeTscRes.stdout
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line.length > 0)
      .map((file) => {
        try {
          return realpathSync(file);
        } catch {
          return resolve(file);
        }
      })
      .filter((file) => file.startsWith(`${realRepoRoot}${sep}`))
      .map((file) => relative(realRepoRoot, file).split(sep).join("/"))
      .filter((rel) => !rel.startsWith("node_modules/"));

    for (const forbiddenTransitiveDts of [
      "dist/node/video/audio.d.ts",
      "dist/node/video/beat-audio.d.ts",
      "dist/node/video/mux.d.ts",
      "dist/node/video/ffmpeg.d.ts",
      "dist/node/video/pool.d.ts",
      "dist/node/video/worker.d.ts",
      "dist/node/video/worker-protocol.d.ts",
    ]) {
      expect(
        listedNodeFiles,
        `dist/node/video/index.d.ts unexpectedly loaded ${forbiddenTransitiveDts}`,
      ).not.toContain(forbiddenTransitiveDts);
    }

    // 2. Direct strict ES2023 types:[] check over EVERY dist/node/video/*.d.ts file
    const allNodeVideoDts = readdirSync(resolve(DIST_DIR, "node/video"))
      .filter((name) => name.endsWith(".d.ts"))
      .map((name) => resolve(DIST_DIR, "node/video", name))
      .toSorted();
    expect(allNodeVideoDts.length).toBeGreaterThanOrEqual(15);

    const allDtsDir = join(consumerDir, "node-video-all-dts-isolated");
    mkdirSync(allDtsDir, { recursive: true });
    const allDtsTsconfigPath = join(allDtsDir, "tsconfig.json");
    writeFileSync(
      allDtsTsconfigPath,
      JSON.stringify(
        {
          compilerOptions: {
            target: "ES2023",
            module: "NodeNext",
            moduleResolution: "NodeNext",
            lib: ["ES2023"],
            types: [],
            strict: true,
            skipLibCheck: false,
            noEmit: true,
          },
          files: allNodeVideoDts,
        },
        null,
        2,
      ),
      "utf8",
    );

    const allDtsRes = spawnSync(process.execPath, [TSC_BIN, "-p", allDtsTsconfigPath], {
      cwd: allDtsDir,
      encoding: "utf8",
    });
    expect(allDtsRes.stderr).toBe("");
    expect(allDtsRes.status, allDtsRes.stdout).toBe(0);

    // 3. Native AbortController.signal assignability under both @types/node and DOM lib with zero casts
    const abortCheckConfigs: readonly {
      readonly name: string;
      readonly lib: readonly string[];
      readonly types: readonly string[];
      readonly typeRoots?: readonly string[];
    }[] = [
      {
        name: "node-types",
        lib: ["ES2023"],
        types: ["node"],
        typeRoots: [resolve(REPO_ROOT, "node_modules/@types")],
      },
      {
        name: "dom-lib",
        lib: ["ES2023", "DOM"],
        types: [],
      },
    ];

    for (const cfg of abortCheckConfigs) {
      const dir = join(consumerDir, `abort-assign-${cfg.name}`);
      mkdirSync(dir, { recursive: true });
      const tsconfigPath = join(dir, "tsconfig.json");
      const entryPath = join(dir, "check.ts");
      writeFileSync(
        tsconfigPath,
        JSON.stringify(
          {
            compilerOptions: {
              target: "ES2023",
              module: "NodeNext",
              moduleResolution: "NodeNext",
              lib: cfg.lib,
              types: cfg.types,
              ...(cfg.typeRoots !== undefined ? { typeRoots: cfg.typeRoots } : {}),
              strict: true,
              skipLibCheck: false,
              noEmit: true,
            },
            files: ["check.ts"],
          },
          null,
          2,
        ),
        "utf8",
      );
      writeFileSync(
        entryPath,
        [
          `import type { CheckVideoOptions, RenderVideoOptions } from "f10-engine/video";`,
          `const ac = new AbortController();`,
          `export const checkOpts: CheckVideoOptions = { signal: ac.signal };`,
          `export const renderOpts: RenderVideoOptions = { outputPath: "out.mp4", signal: ac.signal };`,
        ].join("\n"),
        "utf8",
      );
      const res = spawnSync(process.execPath, [TSC_BIN, "-p", tsconfigPath], {
        cwd: dir,
        encoding: "utf8",
      });
      expect(res.stderr, cfg.name).toBe("");
      expect(res.status, `${cfg.name}:\n${res.stdout}`).toBe(0);
    }
  }, 45_000);
});
