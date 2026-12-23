import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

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

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_DIR = resolve(REPO_ROOT, "dist");
const DIST_VIDEO_BROWSER_URL = pathToFileURL(resolve(DIST_DIR, "video/index.js")).href;
const DIST_VIDEO_NODE_URL = pathToFileURL(resolve(DIST_DIR, "node/video/index.js")).href;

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

    // Verify built .d.ts type export counts (39 browser / 56 Node) and removed types stay absent
    const browserDts = readFileSync(resolve(DIST_DIR, "video/index.d.ts"), "utf8");
    const nodeDts = readFileSync(resolve(DIST_DIR, "node/video/index.d.ts"), "utf8");
    const browserTypes = countExportedTypes(browserDts);
    const nodeTypes = countExportedTypes(nodeDts);

    expect(browserTypes).toHaveLength(39);
    expect(nodeTypes).toHaveLength(56);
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
    for (const removedType of [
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

    // Static transitive graph verification on dist/video/index.js
    const browserGraph = collectTransitiveGraph(resolve(DIST_DIR, "video/index.js"));
    for (const file of browserGraph.files) {
      expect(file.includes("/dist/node/")).toBe(false);
      const src = readFileSync(file, "utf8");
      expect(src).not.toMatch(/["']node:/);
      expect(src).not.toMatch(/["'][^"']*\/node\//);
      expect(src).not.toMatch(/\bprocess\b/);
      expect(src).not.toMatch(/\bBuffer\b/);
      expect(src).not.toMatch(/\brequire\s*\(/);
    }

    // Verify dist/node/video/check.js and dist/node/bin.js stay 100% FFmpeg-free and worker-free
    const forbiddenStaticBasenames = [
      "/audio.js",
      "/mux.js",
      "/pool.js",
      "/worker.js",
      "/render.js",
    ];
    const forbiddenBuiltins = ["node:child_process", "node:worker_threads"];

    const checkGraph = collectTransitiveGraph(resolve(DIST_DIR, "node/video/check.js"));
    for (const basename of forbiddenStaticBasenames) {
      expect(
        checkGraph.files.some((f) => f.endsWith(basename)),
        `check.js leaked ${basename}`,
      ).toBe(false);
    }
    for (const builtin of forbiddenBuiltins) {
      expect(checkGraph.specifiers).not.toContain(builtin);
    }

    const binGraph = collectTransitiveGraph(resolve(DIST_DIR, "node/bin.js"));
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
    const rootBrowserGraph = collectTransitiveGraph(resolve(DIST_DIR, "index.js"));
    const rootNodeGraph = collectTransitiveGraph(resolve(DIST_DIR, "node/root.js"));
    expect(rootBrowserGraph.files.some((f) => f.includes("/video/"))).toBe(false);
    expect(rootNodeGraph.files.some((f) => f.includes("/video/"))).toBe(false);
    expect(CORE_ERROR_CODES).toHaveLength(43);
    expect(ERROR_CODES).toHaveLength(47);
  });

  it("validates checkVideo ownership, option conflicts, and runs caption check before TTS", async () => {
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
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Hello world.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });

    // offline + estimate rejected
    await expect(checkVideo(doc, sb, { offline: true, estimate: true })).rejects.toBeInstanceOf(
      F10Error,
    );

    // All CheckVideoOptions fields validated upfront even when estimate: true
    for (const badOpts of [
      { estimate: true, cacheDir: "   " },
      { estimate: true, concurrency: 0 },
      { estimate: true, trim: "invalid" },
      { estimate: true, trim: {} },
      { estimate: true, trimPrerecorded: "yes" },
      { estimate: true, synthesizer: {} },
      { estimate: true, onProgress: 123 },
      { estimate: true, thresholds: { warnUnreferencedTargets: "yes" } },
      { estimate: true, thresholds: { warnUnreferencedTargets: 1 } },
      // Removed options.video and options.music fail fast with INVALID_VALUE before compile/TTS
      { estimate: true, video: "1080p" },
      { estimate: true, video: { widthPx: 1920, heightPx: 1080, fps: 30 } },
      { estimate: true, music: false },
      { estimate: true, music: { file: "bed.mp3" } },
      { estimate: true, music: { volumeDb: -18 } },
    ]) {
      await expect(async () => {
        await Reflect.apply(checkVideo, undefined, [doc, sb, badOpts]);
      }).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    }

    // Opt-in UNREFERENCED_TARGET policy on public checkVideo(..., { estimate: true })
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

    const defaultUnrefRes = await checkVideo(docWithUnused, sb, { estimate: true });
    expect(defaultUnrefRes.hasErrors).toBe(false);
    expect(defaultUnrefRes.videoReport.unreferencedTargets).toEqual([
      { pageId: "slide1", nodeId: "unused-note" },
    ]);
    expect(defaultUnrefRes.videoReport.warningCount).toBe(0);
    expect(
      defaultUnrefRes.videoReport.diagnostics.some((d) => d.code === "UNREFERENCED_TARGET"),
    ).toBe(false);

    const optInUnrefRes = await checkVideo(docWithUnused, sb, {
      estimate: true,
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
      const res = await checkVideo(compiled, sbWithPreset, { estimate: true });
      expect(res.hasErrors).toBe(false);
      expect(res.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });
      expect(res.durationSource).toBe("estimate");
      expect(Object.hasOwn(res, "audio")).toBe(false);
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

    // Invalid/removed storyboard fields (like `captions`) fail BEFORE burning TTS calls.
    let ttsCalled = false;
    const rawInvalidSb: unknown = {
      voice: { provider: "openai", voiceId: "alloy" },
      captions: { mode: "sidecar" },
      scenes: [scene({ pageId: "slide1", beats: [beat({ id: "b0", caption: "Hi" })] })],
    };
    await expect(
      Reflect.apply(checkVideo, undefined, [
        doc,
        rawInvalidSb,
        {
          ttsOptions: {
            apiKey: "sk-test",
            fetch: () => {
              ttsCalled = true;
              return Promise.reject(new Error("TTS must not run when storyboard validation fails"));
            },
          },
        },
      ]),
    ).rejects.toBeInstanceOf(F10Error);
    expect(ttsCalled).toBe(false);

    // Scenario 2: storyboard.music pre-TTS AUDIO_FILE_NOT_FOUND and FFmpeg-free readability check
    const musicDir = mkdtempSync(join(tmpdir(), "f10-check-music-"));
    try {
      const dummyMp3 = join(musicDir, "bed.mp3");
      writeFileSync(dummyMp3, new Uint8Array([0x49, 0x44, 0x33, 0x03, 0x00]), undefined);

      const sbWithMissingMusic = storyboard({
        voice: { provider: "openai", voiceId: "alloy" },
        music: { file: "missing.mp3", duckDb: -12 },
        scenes: [
          scene({
            pageId: "slide1",
            beats: [
              beat({
                id: "b0",
                caption: "Hello world.",
                actions: [{ effect: "reveal", target: target.node("hero") }],
              }),
            ],
          }),
        ],
      });

      // Missing storyboard music fails with AUDIO_FILE_NOT_FOUND BEFORE any TTS call (0 TTS calls)
      let ttsCalls = 0;
      await expect(
        checkVideo(doc, sbWithMissingMusic, {
          baseDir: musicDir,
          synthesizer: {
            synthesize: () => {
              ttsCalls += 1;
              return Promise.reject(new Error("TTS must not run when music file is missing"));
            },
          },
        }),
      ).rejects.toMatchObject({ name: "VideoError", code: "AUDIO_FILE_NOT_FOUND" });
      expect(ttsCalls).toBe(0);

      // Existing readable .mp3 passes FFmpeg-free checkVideo and populates musicPath
      const sbWithReadableMusic = storyboard({
        voice: { provider: "openai", voiceId: "alloy" },
        music: { file: "bed.mp3", volumeDb: -18, duckDb: -12 },
        scenes: [
          scene({
            pageId: "slide1",
            beats: [
              beat({
                id: "b0",
                caption: "Hello world.",
                actions: [{ effect: "reveal", target: target.node("hero") }],
              }),
            ],
          }),
        ],
      });
      const okMusicRes = await checkVideo(doc, sbWithReadableMusic, {
        baseDir: musicDir,
        estimate: true,
      });
      expect(okMusicRes.hasErrors).toBe(false);
      expect(okMusicRes.musicPath).toBe(dummyMp3);

      // Directory path in storyboard.music.file rejected as AUDIO_FILE_NOT_FOUND
      const sbWithDirMusic = storyboard({
        voice: { provider: "openai", voiceId: "alloy" },
        music: { file: "." },
        scenes: sbWithReadableMusic.scenes,
      });
      await expect(
        checkVideo(doc, sbWithDirMusic, {
          baseDir: musicDir,
          estimate: true,
        }),
      ).rejects.toMatchObject({ name: "VideoError", code: "AUDIO_FILE_NOT_FOUND" });
    } finally {
      rmSync(musicDir, { recursive: true, force: true });
    }

    // Non-instance fonts/images on checkVideo and non-CompiledDocument on openRasterSession throw F10Error
    const { openRasterSession } = await import("../../src/video/runtime.js");
    expect(() => {
      Reflect.apply(openRasterSession, undefined, [{}]);
    }).toThrow(F10Error);
    await expect(
      Reflect.apply(checkVideo, undefined, [doc, sb, { fonts: {}, estimate: true }]),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    await expect(
      Reflect.apply(checkVideo, undefined, [doc, sb, { images: {}, estimate: true }]),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // Pre-aborted signal on checkVideo rejects even under estimate: true
    const aborted = new AbortController();
    aborted.abort(new Error("cancelled"));
    await expect(
      checkVideo(doc, sb, { estimate: true, signal: aborted.signal }),
    ).rejects.toMatchObject({ name: "VideoError", code: "TTS_REQUEST_FAILED" });

    expect(Object.isFrozen(VIDEO_ERROR_CODES)).toBe(true);
  });
});
