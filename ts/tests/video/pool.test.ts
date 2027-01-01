import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { Worker } from "node:worker_threads";

import { afterEach, beforeAll, describe, expect, it } from "vitest";

import {
  F10Error,
  FontSet,
  ImageAssets,
  assetBytes,
  box,
  builtDocument,
  document,
  image,
  page,
  stack,
  text,
  theme,
} from "../../src/index.js";
import { initNode } from "../../src/node/index.js";
import {
  DEFAULT_MAX_IN_FLIGHT,
  DEFAULT_RASTER_WORKERS,
  deriveDraftVideoConfig,
} from "../../src/node/video/config.js";
import { VideoError, isVideoError } from "../../src/node/video/errors.js";
import { renderUnitsWithPool } from "../../src/node/video/pool.js";
import { compileSpecJson, snapshotFontSet, snapshotImageAssets } from "../../src/runtime.js";
import { serializeDocumentValue } from "../../src/validate.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { openRasterSession } from "../../src/video/runtime.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const SAMPLE_FONT_PATH_1 = resolve(REPO_ROOT, "crates/f10-fonts/fonts/InstrumentSans-Variable.ttf");
const SAMPLE_FONT_PATH_2 = resolve(
  REPO_ROOT,
  "examples/meridian-grid-zh/fonts/NotoSansCJKsc-VF.ttf",
);

const VALID_PNG_1X1_A = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const VALID_PNG_1X1_B = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 0, 0, 3, 1, 1, 0,
  24, 221, 141, 176, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

function writeTempWorkerScript(dir: string, name: string, source: string): URL {
  const filePath = join(dir, name);
  writeFileSync(filePath, source, "utf8");
  return pathToFileURL(filePath);
}

beforeAll(() => {
  initNode();
});

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

function buildTwoSceneAnimatedFixture() {
  const baseTheme = theme({
    colors: { bg: "#FFFFFF", ink: "#111827", accent: "#0F766E" },
    fonts: { sans: ["Instrument Sans"] },
    textStyles: {
      title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "ink" },
      body: { fontRole: "sans", size: 14, weight: 400, leading: 18, color: "ink" },
    },
    tableStyles: {},
  });

  const built = builtDocument({
    spec: document({
      defaultTheme: "base",
      defaultPageSize: { width: 320, height: 180 },
      themes: { base: baseTheme },
      pages: [
        page({
          id: "scene1",
          size: { width: 320, height: 180 },
          root: box(
            { padding: 16 },
            stack({ gap: 8 }, [
              box({ id: "title1", width: 240, height: 32, child: text("title", "Quarter One") }),
              box({
                id: "logo",
                width: 40,
                height: 40,
                child: image("badge", { width: 32, height: 32 }),
              }),
            ]),
          ),
        }),
        page({
          id: "scene2",
          size: { width: 320, height: 180 },
          root: box(
            { padding: 16 },
            stack({ gap: 8 }, [
              box({ id: "title2", width: 240, height: 32, child: text("title", "Quarter Two") }),
              box({ id: "body2", width: 240, height: 30, child: text("body", "Steady expansion") }),
            ]),
          ),
        }),
      ],
    }),
    assets: { badge: assetBytes(VALID_PNG_1X1_A) },
  });

  const sb = storyboard({
    scenes: [
      scene({
        pageId: "scene1",
        transition: { type: "fade", durationSec: 0.2 },
        beats: [
          beat({
            id: "b1",
            caption: "Opening metrics.",
            durationSec: 0.4,
            pauseAfter: 0.3,
            actions: [{ effect: "reveal", target: target.node("title1"), durationSec: 0.25 }],
          }),
        ],
      }),
      scene({
        pageId: "scene2",
        beats: [
          beat({
            id: "b2",
            caption: "Second quarter momentum.",
            durationSec: 0.4,
            pauseAfter: 0.1,
            actions: [{ effect: "reveal", target: target.node("body2"), durationSec: 0.25 }],
          }),
        ],
      }),
    ],
  });

  return { built, sb };
}

describe("Scenario 1: FontSet/ImageAssets snapshotting, compileSpecJson fidelity, and deriveDraftVideoConfig", () => {
  it("preserves bundledLatin, valid blobs, insertion order, and isolates Node Buffer & Uint8Array mutations", () => {
    const rawFontBuf1 = Buffer.from(readFileSync(SAMPLE_FONT_PATH_1));
    const originalFont1Copy = new Uint8Array(rawFontBuf1);
    const rawFontUint2 = new Uint8Array(readFileSync(SAMPLE_FONT_PATH_2));
    const originalFont2Copy = new Uint8Array(rawFontUint2);

    const fonts = FontSet.withBundledLatin();
    try {
      fonts.register(rawFontBuf1);
      // Failed register attempt must NOT pollute snapshot blobs
      expect(() => fonts.register(new Uint8Array([1, 2, 3, 4]))).toThrowError(F10Error);
      fonts.register(rawFontUint2);

      // Mutate caller Node Buffer AND Uint8Array in place after register()
      rawFontBuf1.fill(0);
      rawFontUint2.fill(0xff);

      const snap1 = snapshotFontSet(fonts);
      expect(snap1.bundledLatin).toBe(true);
      expect(snap1.blobs).toHaveLength(2);
      expect(Buffer.compare(snap1.blobs[0] ?? new Uint8Array(), originalFont1Copy)).toBe(0);
      expect(Buffer.compare(snap1.blobs[1] ?? new Uint8Array(), originalFont2Copy)).toBe(0);
      expect(Buffer.isBuffer(snap1.blobs[0])).toBe(false);

      // Mutating returned snapshot must NOT corrupt subsequent snapshots
      snap1.blobs[0]?.fill(0x55);
      const snap2 = snapshotFontSet(fonts);
      expect(Buffer.compare(snap2.blobs[0] ?? new Uint8Array(), originalFont1Copy)).toBe(0);
    } finally {
      fonts.dispose();
    }

    // Disposed FontSet throws HANDLE_DISPOSED
    expect(() => snapshotFontSet(fonts)).toThrowError(F10Error);
    try {
      snapshotFontSet(fonts);
    } catch (err: unknown) {
      expect(err).toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });
    }

    // ImageAssets: insertion order preserved on overwrite + Node Buffer & Uint8Array mutation isolation
    const imgBufA = Buffer.from(VALID_PNG_1X1_A);
    const imgUintB = new Uint8Array(VALID_PNG_1X1_B);
    const imgBufAOverwrite = Buffer.from(VALID_PNG_1X1_B);

    const images = new ImageAssets();
    try {
      images.insert("first", imgBufA);
      images.insert("second", imgUintB);
      // Overwrite "first" -> must stay at index 0 (IndexMap insertion order)
      images.insert("first", imgBufAOverwrite);

      // Mutate all caller buffers in place
      imgBufA.fill(0);
      imgUintB.fill(0);
      imgBufAOverwrite.fill(0);

      const imgSnap = snapshotImageAssets(images);
      expect(imgSnap.map(([k]) => k)).toEqual(["first", "second"]);
      expect(imgSnap[0]?.[1]).toEqual(VALID_PNG_1X1_B);
      expect(imgSnap[1]?.[1]).toEqual(VALID_PNG_1X1_B);
      expect(Buffer.isBuffer(imgSnap[0]?.[1])).toBe(false);

      // Mutating returned snapshot must NOT mutate internal entries
      imgSnap[0]?.[1].fill(0xaa);
      const imgSnap2 = snapshotImageAssets(images);
      expect(imgSnap2[0]?.[1]).toEqual(VALID_PNG_1X1_B);
    } finally {
      images.dispose();
    }

    expect(() => snapshotImageAssets(images)).toThrowError(F10Error);
    try {
      snapshotImageAssets(images);
    } catch (err: unknown) {
      expect(err).toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });
    }

    // Reconstruct from snapshots + compileSpecJson and verify byte-identical RGBA8 output
    const { built } = buildTwoSceneAnimatedFixture();
    const specJson = serializeDocumentValue(built.spec);

    const origFonts = FontSet.withBundledLatin();
    const origImages = new ImageAssets();
    origImages.insert("badge", Buffer.from(VALID_PNG_1X1_A));
    const fontSnap = snapshotFontSet(origFonts);
    const imgSnap = snapshotImageAssets(origImages);
    const origCompiled = compileSpecJson(specJson, origFonts, origImages);

    const clonedFonts = fontSnap.bundledLatin ? FontSet.withBundledLatin() : new FontSet();
    for (const blob of fontSnap.blobs) {
      clonedFonts.register(blob);
    }
    const clonedImages = new ImageAssets();
    for (const [k, bytes] of imgSnap) {
      clonedImages.insert(k, bytes);
    }
    const clonedCompiled = compileSpecJson(specJson, clonedFonts, clonedImages);

    try {
      expect(clonedCompiled.summary()).toEqual(origCompiled.summary());
      expect(clonedCompiled.targets()).toEqual(origCompiled.targets());
      const origSess = openRasterSession(origCompiled, {
        size: { type: "canvas", width: 320, height: 180 },
      });
      const clonedSess = openRasterSession(clonedCompiled, {
        size: { type: "canvas", width: 320, height: 180 },
      });
      try {
        expect(Buffer.compare(clonedSess.renderFrame(1).data, origSess.renderFrame(1).data)).toBe(
          0,
        );
      } finally {
        clonedSess.dispose();
        origSess.dispose();
      }
    } finally {
      clonedCompiled.dispose();
      clonedImages.dispose();
      clonedFonts.dispose();
      origCompiled.dispose();
      origImages.dispose();
      origFonts.dispose();
    }
  });

  it("handles empty, non-bundled, bundled-only, 0-byte, prototype-key, non-handle, and forged-prototype snapshot boundaries", () => {
    const rawFont1 = new Uint8Array(readFileSync(SAMPLE_FONT_PATH_1));
    const rawFont2 = new Uint8Array(readFileSync(SAMPLE_FONT_PATH_2));

    // Empty non-bundled FontSet.
    const emptyFonts = new FontSet();
    try {
      expect(snapshotFontSet(emptyFonts)).toEqual({ bundledLatin: false, blobs: [] });

      // Non-bundled FontSet with registered fonts + failed registration.
      emptyFonts.register(rawFont1);
      expect(() => emptyFonts.register(new Uint8Array([9, 8, 7]))).toThrowError(F10Error);
      emptyFonts.register(rawFont2);
      const nonBundledSnap = snapshotFontSet(emptyFonts);
      expect(nonBundledSnap.bundledLatin).toBe(false);
      expect(nonBundledSnap.blobs).toHaveLength(2);
      expect(Buffer.isBuffer(nonBundledSnap.blobs[0])).toBe(false);
      expect(Buffer.isBuffer(nonBundledSnap.blobs[1])).toBe(false);
      expect(Buffer.compare(nonBundledSnap.blobs[0] ?? new Uint8Array(), rawFont1)).toBe(0);
      expect(Buffer.compare(nonBundledSnap.blobs[1] ?? new Uint8Array(), rawFont2)).toBe(0);
    } finally {
      emptyFonts.dispose();
    }

    // Bundled-only FontSet exports zero user blobs (bundled blobs are never copied out of WASM).
    const bundledOnly = FontSet.withBundledLatin();
    try {
      expect(bundledOnly.blobCount()).toBeGreaterThan(0);
      expect(snapshotFontSet(bundledOnly)).toEqual({ bundledLatin: true, blobs: [] });
    } finally {
      bundledOnly.dispose();
    }

    // Empty ImageAssets + 0-byte Uint8Array(0) + empty/prototype keys.
    const images = new ImageAssets();
    try {
      expect(snapshotImageAssets(images)).toEqual([]);

      images.insert("empty", new Uint8Array(0));
      images.insert("", new Uint8Array([1]));
      images.insert("__proto__", new Uint8Array([2, 3]));
      images.insert("toString", new Uint8Array([4]));
      images.insert("constructor", new Uint8Array([5, 6]));
      // Overwrite preserves insertion order.
      images.insert("__proto__", new Uint8Array([7, 8, 9]));

      const snap = snapshotImageAssets(images);
      expect(snap.map(([k]) => k)).toEqual(["empty", "", "__proto__", "toString", "constructor"]);
      expect(snap[0]?.[1]).toBeInstanceOf(Uint8Array);
      expect(Buffer.isBuffer(snap[0]?.[1])).toBe(false);
      expect(snap[0]?.[1].byteLength).toBe(0);
      expect(snap[1]?.[1]).toEqual(new Uint8Array([1]));
      expect(snap[2]?.[1]).toEqual(new Uint8Array([7, 8, 9]));
      expect(snap[3]?.[1]).toEqual(new Uint8Array([4]));
      expect(snap[4]?.[1]).toEqual(new Uint8Array([5, 6]));
    } finally {
      images.dispose();
    }

    // Non-handle arguments reject with F10Error("INVALID_VALUE").
    const liveFonts = new FontSet();
    const liveImages = new ImageAssets();
    try {
      for (const bad of [null, undefined, {}, 42, "fonts", liveImages]) {
        expect(() => {
          Reflect.apply(snapshotFontSet, undefined, [bad]);
        }).toThrowError(F10Error);
        try {
          Reflect.apply(snapshotFontSet, undefined, [bad]);
        } catch (err: unknown) {
          expect(err).toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
        }
      }
      for (const bad of [null, undefined, {}, 42, "images", liveFonts]) {
        expect(() => {
          Reflect.apply(snapshotImageAssets, undefined, [bad]);
        }).toThrowError(F10Error);
        try {
          Reflect.apply(snapshotImageAssets, undefined, [bad]);
        } catch (err: unknown) {
          expect(err).toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
        }
      }
    } finally {
      liveImages.dispose();
      liveFonts.dispose();
    }

    // Forged prototype objects fail JS private-field brand checks with TypeError.
    const forgedFonts: unknown = Object.create(FontSet.prototype);
    expect(() => {
      Reflect.apply(snapshotFontSet, undefined, [forgedFonts]);
    }).toThrow(TypeError);

    const forgedImages: unknown = Object.create(ImageAssets.prototype);
    expect(() => {
      Reflect.apply(snapshotImageAssets, undefined, [forgedImages]);
    }).toThrow(TypeError);
  });

  it("derives draft configs accurately across all presets and rejects invalid VideoConfig inputs", () => {
    expect(DEFAULT_RASTER_WORKERS).toBe(4);
    expect(DEFAULT_MAX_IN_FLIGHT).toBe(8);

    expect(deriveDraftVideoConfig(VIDEO_PRESETS["1080p"])).toEqual({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
    });
    expect(deriveDraftVideoConfig(VIDEO_PRESETS.vertical1080p)).toEqual({
      widthPx: 720,
      heightPx: 1280,
      fps: 15,
    });
    expect(deriveDraftVideoConfig(VIDEO_PRESETS.square1080p)).toEqual({
      widthPx: 720,
      heightPx: 720,
      fps: 15,
    });
    expect(deriveDraftVideoConfig(VIDEO_PRESETS.portrait4x5)).toEqual({
      widthPx: 720,
      heightPx: 900,
      fps: 15,
    });
    expect(deriveDraftVideoConfig({ widthPx: 1280, heightPx: 720, fps: 15 })).toEqual({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
    });
    expect(deriveDraftVideoConfig({ widthPx: 3840, heightPx: 2160, fps: 60 })).toEqual({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
    });
    // Preserves sub-720p dimensions and low fps
    expect(deriveDraftVideoConfig({ widthPx: 640, heightPx: 360, fps: 10 })).toEqual({
      widthPx: 640,
      heightPx: 360,
      fps: 10,
    });

    for (const bad of [
      { widthPx: 1921, heightPx: 1080, fps: 30 },
      { widthPx: 1920, heightPx: 0, fps: 30 },
      { widthPx: 1920, heightPx: 1080, fps: 0 },
      { widthPx: 1920, heightPx: 1080, fps: 29.97 },
      { widthPx: 1920, heightPx: 1080, fps: 30, extra: true },
      { widthPx: 4, heightPx: 20_000, fps: 500 },
      { widthPx: 16_384, heightPx: 16_384, fps: 30 },
      { widthPx: 1920, heightPx: 1080, fps: 121 },
    ]) {
      expect(() => Reflect.apply(deriveDraftVideoConfig, undefined, [bad])).toThrowError(F10Error);
    }
  });
});

function countActiveWorkerResources(): number {
  return process.getActiveResourcesInfo().filter((kind) => kind === "Worker").length;
}

describe("Scenario 2: Multi-worker pool parity, bounded in-flight window, and single-worker fast path", () => {
  it("renders bit-for-bit identical RGBA8 frames in strict order across workers=1, 2, 4 and handles empty/single plans", async () => {
    const activeWorkersBefore = countActiveWorkerResources();
    const { built, sb } = buildTwoSceneAnimatedFixture();
    const specJson = serializeDocumentValue(built.spec);
    const fonts = FontSet.withBundledLatin();
    const images = new ImageAssets();
    images.insert("badge", VALID_PNG_1X1_A);
    const compiled = compileSpecJson(specJson, fonts, images);
    const fontSnap = snapshotFontSet(fonts);
    const imgSnap = snapshotImageAssets(images);

    const video = { widthPx: 320, heightPx: 180, fps: 15 };
    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets: compiled.targets(),
      video,
    });
    expect(timeline.renderPlan.length).toBeGreaterThan(5);
    expect(timeline.renderPlan.some((r) => r.unit.type === "transition")).toBe(true);

    try {
      // Empty renderPlan -> zero workers, zero frames
      const emptyStats = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnap.bundledLatin,
        fontBlobs: fontSnap.blobs,
        imageEntries: imgSnap,
        widthPx: video.widthPx,
        heightPx: video.heightPx,
        renderPlan: [],
        workers: 4,
        maxInFlight: 8,
        onFrame: () => {
          throw new Error("should never be called on empty plan");
        },
      });
      expect(emptyStats).toEqual({
        effectiveWorkers: 0,
        maxInFlight: 8,
        renderedUnits: 0,
        usedWorkerThreads: false,
      });

      // Single-unit plan with workers=4 -> effectiveWorkers=1 in-process fast path
      const singlePlan = timeline.renderPlan.slice(0, 1);
      const singleStats = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnap.bundledLatin,
        fontBlobs: fontSnap.blobs,
        imageEntries: imgSnap,
        widthPx: video.widthPx,
        heightPx: video.heightPx,
        renderPlan: singlePlan,
        workers: 4,
        maxInFlight: 8,
        compiled,
        onFrame: () => undefined,
      });
      expect(singleStats).toEqual({
        effectiveWorkers: 1,
        maxInFlight: 8,
        renderedUnits: 1,
        usedWorkerThreads: false,
      });
      // Caller-supplied CompiledDocument must remain live!
      expect(compiled.disposed).toBe(false);

      // workers=1 in-process fast path
      const order1: number[] = [];
      const frames1: Uint8Array[] = [];
      const stats1 = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnap.bundledLatin,
        fontBlobs: fontSnap.blobs,
        imageEntries: imgSnap,
        widthPx: video.widthPx,
        heightPx: video.heightPx,
        renderPlan: timeline.renderPlan,
        workers: 1,
        maxInFlight: 4,
        compiled,
        onFrame: (idx, _run, rgba) => {
          order1.push(idx);
          frames1.push(new Uint8Array(rgba));
        },
      });
      expect(stats1.usedWorkerThreads).toBe(false);
      expect(stats1.effectiveWorkers).toBe(1);
      expect(order1).toEqual(timeline.renderPlan.map((_, i) => i));

      // workers=2 thread pool
      const order2: number[] = [];
      const frames2: Uint8Array[] = [];
      const stats2 = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnap.bundledLatin,
        fontBlobs: fontSnap.blobs,
        imageEntries: imgSnap,
        widthPx: video.widthPx,
        heightPx: video.heightPx,
        renderPlan: timeline.renderPlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: (idx, _run, rgba) => {
          order2.push(idx);
          frames2.push(new Uint8Array(rgba));
        },
      });
      expect(stats2.usedWorkerThreads).toBe(true);
      expect(stats2.effectiveWorkers).toBe(2);
      expect(order2).toEqual(order1);
      expect(frames2).toHaveLength(frames1.length);
      for (let i = 0; i < frames1.length; i += 1) {
        const actual = frames2[i];
        const expected = frames1[i];
        expect(actual).toBeDefined();
        expect(expected).toBeDefined();
        if (actual !== undefined && expected !== undefined) {
          expect(Buffer.compare(actual, expected)).toBe(0);
        }
      }

      // workers=4 with maxInFlight=3 (effectiveWorkers capped to min(4, N, 3) = 3)
      const order4: number[] = [];
      const frames4: Uint8Array[] = [];
      const stats4 = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnap.bundledLatin,
        fontBlobs: fontSnap.blobs,
        imageEntries: imgSnap,
        widthPx: video.widthPx,
        heightPx: video.heightPx,
        renderPlan: timeline.renderPlan,
        workers: 4,
        maxInFlight: 3,
        onFrame: (idx, _run, rgba) => {
          order4.push(idx);
          frames4.push(new Uint8Array(rgba));
        },
      });
      expect(stats4.usedWorkerThreads).toBe(true);
      expect(stats4.effectiveWorkers).toBe(3);
      expect(stats4.maxInFlight).toBe(3);
      expect(order4).toEqual(order1);
      for (let i = 0; i < frames1.length; i += 1) {
        const actual = frames4[i];
        const expected = frames1[i];
        expect(actual).toBeDefined();
        expect(expected).toBeDefined();
        if (actual !== undefined && expected !== undefined) {
          expect(Buffer.compare(actual, expected)).toBe(0);
        }
      }
    } finally {
      compiled.dispose();
      images.dispose();
      fonts.dispose();
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);
  });

  it("enforces bounded inFlight + readyMap <= maxInFlight window without head-of-line deadlock", async () => {
    const dir = makeTempDir("f10-pool-window-");
    const logPath = join(dir, "dispatched.log");
    const workerUrl = writeTempWorkerScript(
      dir,
      "window-worker.mjs",
      [
        `import { appendFileSync } from "node:fs";`,
        `import { parentPort, workerData } from "node:worker_threads";`,
        `const { workerId, widthPx, heightPx } = workerData;`,
        `const expectedBytes = widthPx * heightPx * 4;`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "shutdown") {`,
        `    parentPort.postMessage({ type: "closed", workerId });`,
        `    parentPort.close();`,
        `    return;`,
        `  }`,
        `  if (msg.type === "render") {`,
        `    appendFileSync(${JSON.stringify(logPath)}, msg.jobId + "\\n");`,
        `    // Make jobId 0 slower than jobId 1 & 2 to force out-of-order completion and reorder buffering`,
        `    const delayMs = msg.jobId % 3 === 0 ? 35 : 5;`,
        `    setTimeout(() => {`,
        `      const buf = new ArrayBuffer(expectedBytes);`,
        `      new Uint8Array(buf).fill(msg.jobId & 0xff);`,
        `      parentPort.postMessage({ type: "result", workerId, jobId: msg.jobId, width: widthPx, height: heightPx, buffer: buf }, [buf]);`,
        `    }, delayMs);`,
        `  }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId });`,
      ].join("\n"),
    );

    const syntheticPlan = Array.from({ length: 10 }, (_, idx) => ({
      startFrame: idx,
      repeatCount: 1,
      isStaticHold: false,
      unit: {
        type: "frame" as const,
        page: 1,
        pageId: "p1",
        sceneIndex: 0,
        state: {},
      },
    }));

    const maxInFlight = 3;
    const receivedOrder: number[] = [];
    const maxObservedLead: number[] = [];

    const stats = await renderUnitsWithPool({
      specJson: "{}",
      bundledLatinFonts: false,
      fontBlobs: [],
      imageEntries: [],
      widthPx: 4,
      heightPx: 4,
      renderPlan: syntheticPlan,
      workers: 3,
      maxInFlight,
      workerUrl,
      onFrame: async (runIndex, _run, rgba) => {
        receivedOrder.push(runIndex);
        expect(rgba[0]).toBe(runIndex & 0xff);
        // Pause on runIndex to let workers fill the window up to maxInFlight
        await new Promise((r) => setTimeout(r, 30));
        const lines = readFileSync(logPath, "utf8").trim().split("\n").filter(Boolean);
        const dispatchedIds = lines.map(Number);
        const maxDispatched = Math.max(...dispatchedIds);
        // After popping runIndex, nextToYield = runIndex + 1, so maxDispatched must be <= runIndex + maxInFlight
        maxObservedLead.push(maxDispatched - runIndex);
        expect(maxDispatched - runIndex).toBeLessThanOrEqual(maxInFlight);
      },
    });

    expect(stats.renderedUnits).toBe(10);
    expect(receivedOrder).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    expect(Math.max(...maxObservedLead)).toBeLessThanOrEqual(maxInFlight);
  });
});

describe("Scenario 3: Worker crash, init failure, truncated frame, premature exit, and AbortSignal teardown", () => {
  const dummyPlan = Array.from({ length: 6 }, (_, idx) => ({
    startFrame: idx,
    repeatCount: 1,
    isStaticHold: false,
    unit: {
      type: "frame" as const,
      page: 1,
      pageId: "p1",
      sceneIndex: 0,
      state: {},
    },
  }));

  it("handles worker init-error (generic & F10Error rehydration) and terminates sibling workers cleanly", async () => {
    const dir = makeTempDir("f10-pool-init-err-");

    const initGenericWorker = writeTempWorkerScript(
      dir,
      "init-generic.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `if (workerData.workerId === 1) {`,
        `  parentPort.postMessage({ type: "init-error", workerId: 1, error: { kind: "generic", message: "boom on boot" } });`,
        `  parentPort.close();`,
        `} else {`,
        `  parentPort.on("message", () => {});`,
        `  parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
        `}`,
      ].join("\n"),
    );

    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: initGenericWorker,
        onFrame: () => undefined,
      });
      throw new Error("expected rejection");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("WORKER_FAILED");
        expect(err.workerId).toBe(1);
        expect(err.message).toContain("boom on boot");
      }
    }

    const initF10Worker = writeTempWorkerScript(
      dir,
      "init-f10.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.postMessage({`,
        `  type: "init-error",`,
        `  workerId: workerData.workerId,`,
        `  error: { kind: "f10", code: "INVALID_FONT", message: "bad font in worker", astPath: "themes.base" },`,
        `});`,
        `parentPort.close();`,
      ].join("\n"),
    );

    await expect(
      renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: initF10Worker,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({
      name: "F10Error",
      code: "INVALID_FONT",
      message: "bad font in worker",
      astPath: "themes.base",
    });
  });

  it("handles mid-render throws, truncated RGBA bytes, mismatched jobId, and premature exits (code 17 and code 0)", async () => {
    const dir = makeTempDir("f10-pool-faults-");

    // 1. Mid-render throw
    const throwWorker = writeTempWorkerScript(
      dir,
      "throw-mid.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") { throw new Error("uncaught worker crash"); }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );
    let midThrowErr: unknown;
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: throwWorker,
        onFrame: () => undefined,
      });
    } catch (err: unknown) {
      midThrowErr = err;
    }
    expect(isVideoError(midThrowErr)).toBe(true);
    if (isVideoError(midThrowErr)) {
      expect(midThrowErr.code).toBe("WORKER_FAILED");
      expect(midThrowErr.message).toContain("uncaught worker crash");
    }

    // 2. Truncated RGBA buffer
    const truncatedWorker = writeTempWorkerScript(
      dir,
      "truncated.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") {`,
        `    const buf = new ArrayBuffer(4);`,
        `    parentPort.postMessage({ type: "result", workerId: workerData.workerId, jobId: msg.jobId, width: 4, height: 4, buffer: buf }, [buf]);`,
        `  }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );
    await expect(
      renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: truncatedWorker,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "WORKER_FAILED" });

    // 3. Premature exit non-zero (exitCode: 17)
    const exit17Worker = writeTempWorkerScript(
      dir,
      "exit17.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") { process.exit(17); }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: exit17Worker,
        onFrame: () => undefined,
      });
      throw new Error("expected rejection");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("WORKER_FAILED");
        expect(err.exitCode).toBe(17);
        expect(typeof err.workerId).toBe("number");
      }
    }

    // 4. Premature exit with code 0 before shutdown
    const exit0Worker = writeTempWorkerScript(dir, "exit0.mjs", `process.exit(0);\n`);
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: exit0Worker,
        onFrame: () => undefined,
      });
      throw new Error("expected rejection");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("WORKER_FAILED");
        expect(err.exitCode).toBe(0);
      }
    }

    // 5. Mismatched jobId response
    const badJobIdWorker = writeTempWorkerScript(
      dir,
      "bad-jobid.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") {`,
        `    const buf = new ArrayBuffer(64);`,
        `    parentPort.postMessage({ type: "result", workerId: workerData.workerId, jobId: msg.jobId + 99, width: 4, height: 4, buffer: buf }, [buf]);`,
        `  }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );
    await expect(
      renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: badJobIdWorker,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "WORKER_FAILED" });

    // 6. Mid-render structured F10Error rehydration
    const midF10Worker = writeTempWorkerScript(
      dir,
      "mid-f10.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") {`,
        `    parentPort.postMessage({ type: "error", workerId: workerData.workerId, jobId: msg.jobId, error: { kind: "f10", code: "INVALID_FRAME_STATE", message: "bad frame state" } });`,
        `  }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );
    await expect(
      renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: midF10Worker,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({
      name: "F10Error",
      code: "INVALID_FRAME_STATE",
      message: "bad frame state",
    });
  });

  it("handles already-aborted and mid-render AbortSignal cleanly without workerId", async () => {
    const dir = makeTempDir("f10-pool-abort-");

    // Pre-aborted signal rejects upfront without spawning workers
    const preAborted = new AbortController();
    const customReason = new Error("stop before start");
    preAborted.abort(customReason);
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        signal: preAborted.signal,
        onFrame: () => undefined,
      });
      throw new Error("expected abort");
    } catch (err: unknown) {
      expect(err).toBeInstanceOf(VideoError);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_ABORTED");
        expect(Object.hasOwn(err, "workerId")).toBe(false);
        expect(err.cause).toBe(customReason);
      }
    }

    // Mid-render abort terminates hanging workers cleanly
    const slowWorker = writeTempWorkerScript(
      dir,
      "slow-abort.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.on("message", (msg) => {`,
        `  if (msg.type === "render") {`,
        `    setTimeout(() => {`,
        `      const buf = new ArrayBuffer(64);`,
        `      parentPort.postMessage({ type: "result", workerId: workerData.workerId, jobId: msg.jobId, width: 4, height: 4, buffer: buf }, [buf]);`,
        `    }, 5_000);`,
        `  }`,
        `});`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
      ].join("\n"),
    );

    const midController = new AbortController();
    setTimeout(() => {
      midController.abort(new Error("mid-flight cancel"));
    }, 40);

    const activeWorkersBeforeAbort = countActiveWorkerResources();
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: slowWorker,
        signal: midController.signal,
        onFrame: () => undefined,
      });
      throw new Error("expected mid-render abort");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_ABORTED");
        expect(Object.hasOwn(err, "workerId")).toBe(false);
      }
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBeforeAbort);

    // Mid-render abort on workers=1 in-process fast path
    const { built, sb } = buildTwoSceneAnimatedFixture();
    const specJson = serializeDocumentValue(built.spec);
    const fonts = FontSet.withBundledLatin();
    const images = new ImageAssets();
    images.insert("badge", VALID_PNG_1X1_A);
    const compiled = compileSpecJson(specJson, fonts, images);
    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets: compiled.targets(),
      video: { widthPx: 160, heightPx: 90, fps: 15 },
    });
    const inProcController = new AbortController();
    try {
      await expect(
        renderUnitsWithPool({
          specJson,
          bundledLatinFonts: true,
          fontBlobs: [],
          imageEntries: [["badge", VALID_PNG_1X1_A]],
          widthPx: 160,
          heightPx: 90,
          renderPlan: timeline.renderPlan,
          workers: 1,
          maxInFlight: 2,
          compiled,
          signal: inProcController.signal,
          onFrame: (idx) => {
            if (idx === 0) {
              inProcController.abort(new Error("stop in-process"));
            }
          },
        }),
      ).rejects.toMatchObject({ name: "VideoError", code: "VIDEO_ABORTED" });
    } finally {
      compiled.dispose();
      images.dispose();
      fonts.dispose();
    }
  });

  it("replies with structured INVALID_VALUE errors on malformed RasterWorkerRequest directly against dist/node/video/worker.js and handles optional-jobId error replies in pool", async () => {
    const activeWorkersBefore = countActiveWorkerResources();
    const { built } = buildTwoSceneAnimatedFixture();
    const specJson = serializeDocumentValue(built.spec);
    const realWorkerUrl = pathToFileURL(resolve(REPO_ROOT, "dist/node/video/worker.js"));

    // 1. Direct malformed IPC replies against real compiled dist/node/video/worker.js
    const worker = new Worker(realWorkerUrl, {
      workerData: {
        workerId: 0,
        specJson,
        bundledLatinFonts: true,
        fontBlobs: [],
        imageEntries: [["badge", VALID_PNG_1X1_A]],
        widthPx: 160,
        heightPx: 90,
      },
      execArgv: [],
    });

    const nextMessage = (): Promise<unknown> =>
      new Promise<unknown>((resolveMsg, rejectMsg) => {
        const timer = setTimeout(() => {
          rejectMsg(new Error("timed out waiting for real worker IPC reply"));
        }, 5_000);
        worker.once("message", (msg: unknown) => {
          clearTimeout(timer);
          resolveMsg(msg);
        });
        worker.once("error", (err: Error) => {
          clearTimeout(timer);
          rejectMsg(err);
        });
      });

    try {
      const ready = await nextMessage();
      expect(ready).toEqual({ type: "ready", workerId: 0 });

      // Malformed render request WITH valid jobId -> echoes jobId cleanly
      const withJobIdPromise = nextMessage();
      worker.postMessage({ type: "render", jobId: 7, unit: { type: "invalid" } }, []);
      const withJobIdReply = await withJobIdPromise;
      expect(withJobIdReply).toEqual({
        type: "error",
        workerId: 0,
        jobId: 7,
        error: {
          kind: "f10",
          code: "INVALID_VALUE",
          message: "malformed RasterWorkerRequest payload",
        },
      });

      // Malformed request WITHOUT jobId -> omits jobId property cleanly
      const withoutJobIdPromise = nextMessage();
      worker.postMessage("not-an-object", []);
      const withoutJobIdReply = await withoutJobIdPromise;
      expect(withoutJobIdReply).toEqual({
        type: "error",
        workerId: 0,
        error: {
          kind: "f10",
          code: "INVALID_VALUE",
          message: "malformed RasterWorkerRequest payload",
        },
      });
      expect(
        typeof withoutJobIdReply === "object" &&
          withoutJobIdReply !== null &&
          Object.hasOwn(withoutJobIdReply, "jobId"),
      ).toBe(false);

      // Malformed request with invalid negative jobId -> omits jobId property cleanly
      const badJobIdPromise = nextMessage();
      worker.postMessage({ type: "render", jobId: -3, unit: {} }, []);
      const badJobIdReply = await badJobIdPromise;
      expect(badJobIdReply).toEqual({
        type: "error",
        workerId: 0,
        error: {
          kind: "f10",
          code: "INVALID_VALUE",
          message: "malformed RasterWorkerRequest payload",
        },
      });
      expect(
        typeof badJobIdReply === "object" &&
          badJobIdReply !== null &&
          Object.hasOwn(badJobIdReply, "jobId"),
      ).toBe(false);

      // Worker remains healthy and processes shutdown cleanly
      const closedPromise = nextMessage();
      const exitPromise = new Promise<number>((resolveExit) => {
        worker.once("exit", (code: number) => resolveExit(code));
      });
      worker.postMessage({ type: "shutdown" }, []);
      expect(await closedPromise).toEqual({ type: "closed", workerId: 0 });
      expect(await exitPromise).toBe(0);
    } finally {
      await worker.terminate();
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    // 2. Pool handling of `{ type: "error", workerId, error }` without jobId (and rejecting invalid non-undefined jobId)
    const dir = makeTempDir("f10-pool-protocol-err-");
    const idleGenericErrWorker = writeTempWorkerScript(
      dir,
      "idle-generic-err.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
        `if (workerData.workerId === 0) {`,
        `  setTimeout(() => {`,
        `    parentPort.postMessage({`,
        `      type: "error",`,
        `      workerId: 0,`,
        `      error: { kind: "generic", message: "idle protocol fault" },`,
        `    });`,
        `  }, 15);`,
        `} else {`,
        `  parentPort.on("message", () => {});`,
        `}`,
      ].join("\n"),
    );

    let genericProtoErr: unknown;
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: idleGenericErrWorker,
        onFrame: () => undefined,
      });
    } catch (err: unknown) {
      genericProtoErr = err;
    }
    expect(isVideoError(genericProtoErr)).toBe(true);
    if (isVideoError(genericProtoErr)) {
      expect(genericProtoErr.code).toBe("WORKER_FAILED");
      expect(genericProtoErr.workerId).toBe(0);
      expect(genericProtoErr.message).toContain("reported protocol error");
      expect(genericProtoErr.message).toContain("idle protocol fault");
      expect(genericProtoErr.message).not.toContain("undefined");
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    const idleF10ErrWorker = writeTempWorkerScript(
      dir,
      "idle-f10-err.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
        `if (workerData.workerId === 0) {`,
        `  parentPort.postMessage({`,
        `    type: "error",`,
        `    workerId: 0,`,
        `    error: { kind: "f10", code: "INVALID_VALUE", message: "malformed RasterWorkerRequest payload" },`,
        `  });`,
        `} else {`,
        `  parentPort.on("message", () => {});`,
        `}`,
      ].join("\n"),
    );
    await expect(
      renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: idleF10ErrWorker,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({
      name: "F10Error",
      code: "INVALID_VALUE",
      message: "malformed RasterWorkerRequest payload",
    });
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    const badJobIdErrWorker = writeTempWorkerScript(
      dir,
      "bad-jobid-err.mjs",
      [
        `import { parentPort, workerData } from "node:worker_threads";`,
        `parentPort.postMessage({ type: "ready", workerId: workerData.workerId });`,
        `if (workerData.workerId === 0) {`,
        `  parentPort.postMessage({`,
        `    type: "error",`,
        `    workerId: 0,`,
        `    jobId: -1,`,
        `    error: { kind: "generic", message: "invalid jobId field" },`,
        `  });`,
        `} else {`,
        `  parentPort.on("message", () => {});`,
        `}`,
      ].join("\n"),
    );
    let badJobIdErr: unknown;
    try {
      await renderUnitsWithPool({
        specJson: "{}",
        bundledLatinFonts: false,
        fontBlobs: [],
        imageEntries: [],
        widthPx: 4,
        heightPx: 4,
        renderPlan: dummyPlan,
        workers: 2,
        maxInFlight: 4,
        workerUrl: badJobIdErrWorker,
        onFrame: () => undefined,
      });
    } catch (err: unknown) {
      badJobIdErr = err;
    }
    expect(isVideoError(badJobIdErr)).toBe(true);
    if (isVideoError(badJobIdErr)) {
      expect(badJobIdErr.code).toBe("WORKER_FAILED");
      expect(badJobIdErr.message).toContain("malformed IPC response");
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);
  });

  it("rehydrates real-worker init and mid-render F10Errors across workers: 2 with default worker.js and leaks zero worker resources", async () => {
    const activeWorkersBefore = countActiveWorkerResources();
    const { built } = buildTwoSceneAnimatedFixture();
    const validSpecJson = serializeDocumentValue(built.spec);
    const validImages: readonly (readonly [string, Uint8Array])[] = [["badge", VALID_PNG_1X1_A]];

    const firstRun = {
      startFrame: 0,
      repeatCount: 1,
      isStaticHold: false,
      unit: {
        type: "frame" as const,
        page: 1,
        pageId: "scene1",
        sceneIndex: 0,
        state: {},
      },
    };
    const twoUnitPlan = [
      firstRun,
      {
        startFrame: 1,
        repeatCount: 1,
        isStaticHold: false,
        unit: {
          type: "frame" as const,
          page: 2,
          pageId: "scene2",
          sceneIndex: 1,
          state: {},
        },
      },
    ];

    // 1. Invalid specJson -> F10Error("INVALID_JSON") via real worker init-error
    await expect(
      renderUnitsWithPool({
        specJson: "{ not valid json",
        bundledLatinFonts: true,
        fontBlobs: [],
        imageEntries: validImages,
        widthPx: 160,
        heightPx: 90,
        renderPlan: twoUnitPlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_JSON" });
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    // 2. Invalid fontBlobs -> F10Error("INVALID_FONT") via real worker init-error
    await expect(
      renderUnitsWithPool({
        specJson: validSpecJson,
        bundledLatinFonts: true,
        fontBlobs: [new Uint8Array([1, 2, 3, 4])],
        imageEntries: validImages,
        widthPx: 160,
        heightPx: 90,
        renderPlan: twoUnitPlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_FONT" });
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    // 3. Unknown theme -> F10Error("UNKNOWN_THEME") preserving astPath via real worker init-error
    const unknownThemeSpecJson = serializeDocumentValue({
      ...built.spec,
      defaultTheme: "missing_theme",
    });
    let unknownThemeErr: unknown;
    try {
      await renderUnitsWithPool({
        specJson: unknownThemeSpecJson,
        bundledLatinFonts: true,
        fontBlobs: [],
        imageEntries: validImages,
        widthPx: 160,
        heightPx: 90,
        renderPlan: twoUnitPlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: () => undefined,
      });
    } catch (err: unknown) {
      unknownThemeErr = err;
    }
    expect(unknownThemeErr).toBeInstanceOf(F10Error);
    if (unknownThemeErr instanceof F10Error) {
      expect(unknownThemeErr.code).toBe("UNKNOWN_THEME");
      expect(unknownThemeErr.astPath).toBe("defaultTheme");
    }
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    // 4. Out-of-range page -> F10Error("INVALID_PAGE_SELECTOR") via real worker mid-render error
    const outOfRangePagePlan = [
      firstRun,
      {
        startFrame: 1,
        repeatCount: 1,
        isStaticHold: false,
        unit: {
          type: "frame" as const,
          page: 99,
          pageId: "scene99",
          sceneIndex: 1,
          state: {},
        },
      },
    ];
    await expect(
      renderUnitsWithPool({
        specJson: validSpecJson,
        bundledLatinFonts: true,
        fontBlobs: [],
        imageEntries: validImages,
        widthPx: 160,
        heightPx: 90,
        renderPlan: outOfRangePagePlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_PAGE_SELECTOR" });
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);

    // 5. Out-of-range frame opacity -> F10Error("INVALID_FRAME_STATE") via real worker mid-render error
    const badOpacityPlan = [
      firstRun,
      {
        startFrame: 1,
        repeatCount: 1,
        isStaticHold: false,
        unit: {
          type: "frame" as const,
          page: 1,
          pageId: "scene1",
          sceneIndex: 0,
          state: {
            overrides: [{ target: { type: "node" as const, id: "title1" }, opacity: 2.0 }],
          },
        },
      },
    ];
    await expect(
      renderUnitsWithPool({
        specJson: validSpecJson,
        bundledLatinFonts: true,
        fontBlobs: [],
        imageEntries: validImages,
        widthPx: 160,
        heightPx: 90,
        renderPlan: badOpacityPlan,
        workers: 2,
        maxInFlight: 4,
        onFrame: () => undefined,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_FRAME_STATE" });
    expect(countActiveWorkerResources()).toBe(activeWorkersBefore);
  }, 20_000);
});
