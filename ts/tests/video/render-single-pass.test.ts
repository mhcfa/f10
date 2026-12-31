import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as PoolModule from "../../src/node/video/pool.js";
import type * as RuntimeModule from "../../src/runtime.js";
import type * as BuildersModule from "../../src/video/builders.js";
import type * as ResolverModule from "../../src/video/resolver/index.js";
import type * as TimelineModule from "../../src/video/timeline/index.js";

interface CapturedPoolCall {
  readonly fontBlobs: readonly Uint8Array[];
  readonly imageEntries: readonly (readonly [string, Uint8Array])[];
}

const counts = vi.hoisted(
  (): {
    normalizeStoryboardSpec: number;
    resolveNormalizedStoryboard: number;
    resolveStoryboard: number;
    analyzeResolvedVideoTimeline: number;
    solveVideoTimeline: number;
    snapshotFontSet: number;
    snapshotImageAssets: number;
    poolCalls: CapturedPoolCall[];
  } => ({
    normalizeStoryboardSpec: 0,
    resolveNormalizedStoryboard: 0,
    resolveStoryboard: 0,
    analyzeResolvedVideoTimeline: 0,
    solveVideoTimeline: 0,
    snapshotFontSet: 0,
    snapshotImageAssets: 0,
    poolCalls: [],
  }),
);

vi.mock("../../src/node/video/pool.js", async (importOriginal) => {
  const actual = await importOriginal<typeof PoolModule>();
  return {
    ...actual,
    renderUnitsWithPool: (
      ...args: Parameters<typeof actual.renderUnitsWithPool>
    ): ReturnType<typeof actual.renderUnitsWithPool> => {
      const [input] = args;
      counts.poolCalls.push({
        fontBlobs: input.fontBlobs,
        imageEntries: input.imageEntries,
      });
      return actual.renderUnitsWithPool(...args);
    },
  };
});

vi.mock("../../src/runtime.js", async (importOriginal) => {
  const actual = await importOriginal<typeof RuntimeModule>();
  return {
    ...actual,
    snapshotFontSet: (
      ...args: Parameters<typeof actual.snapshotFontSet>
    ): ReturnType<typeof actual.snapshotFontSet> => {
      counts.snapshotFontSet += 1;
      return actual.snapshotFontSet(...args);
    },
    snapshotImageAssets: (
      ...args: Parameters<typeof actual.snapshotImageAssets>
    ): ReturnType<typeof actual.snapshotImageAssets> => {
      counts.snapshotImageAssets += 1;
      return actual.snapshotImageAssets(...args);
    },
  };
});

vi.mock("../../src/video/builders.js", async (importOriginal) => {
  const actual = await importOriginal<typeof BuildersModule>();
  return {
    ...actual,
    normalizeStoryboardSpec: (
      ...args: Parameters<typeof actual.normalizeStoryboardSpec>
    ): ReturnType<typeof actual.normalizeStoryboardSpec> => {
      counts.normalizeStoryboardSpec += 1;
      return actual.normalizeStoryboardSpec(...args);
    },
  };
});

vi.mock("../../src/video/resolver/index.js", async (importOriginal) => {
  const actual = await importOriginal<typeof ResolverModule>();
  return {
    ...actual,
    resolveNormalizedStoryboard: (
      ...args: Parameters<typeof actual.resolveNormalizedStoryboard>
    ): ReturnType<typeof actual.resolveNormalizedStoryboard> => {
      counts.resolveNormalizedStoryboard += 1;
      return actual.resolveNormalizedStoryboard(...args);
    },
    resolveStoryboard: (
      ...args: Parameters<typeof actual.resolveStoryboard>
    ): ReturnType<typeof actual.resolveStoryboard> => {
      counts.resolveStoryboard += 1;
      return actual.resolveStoryboard(...args);
    },
  };
});

vi.mock("../../src/video/timeline/index.js", async (importOriginal) => {
  const actual = await importOriginal<typeof TimelineModule>();
  return {
    ...actual,
    analyzeResolvedVideoTimeline: (
      ...args: Parameters<typeof actual.analyzeResolvedVideoTimeline>
    ): ReturnType<typeof actual.analyzeResolvedVideoTimeline> => {
      counts.analyzeResolvedVideoTimeline += 1;
      return actual.analyzeResolvedVideoTimeline(...args);
    },
    solveVideoTimeline: (
      ...args: Parameters<typeof actual.solveVideoTimeline>
    ): ReturnType<typeof actual.solveVideoTimeline> => {
      counts.solveVideoTimeline += 1;
      return actual.solveVideoTimeline(...args);
    },
  };
});

import {
  FontSet,
  ImageAssets,
  assetBytes,
  assetFile,
  box,
  builtDocument,
  document,
  fontDir,
  image,
  page,
  stack,
  text,
  theme,
} from "../../src/index.js";
import { initNode } from "../../src/node/index.js";
import { renderVideo } from "../../src/node/video/render.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { encodeWavPcm16 } from "./wav-helpers.js";

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

function resetCounts(): void {
  counts.normalizeStoryboardSpec = 0;
  counts.resolveNormalizedStoryboard = 0;
  counts.resolveStoryboard = 0;
  counts.analyzeResolvedVideoTimeline = 0;
  counts.solveVideoTimeline = 0;
  counts.snapshotFontSet = 0;
  counts.snapshotImageAssets = 0;
  counts.poolCalls.length = 0;
}

function makeImageDoc(fontFamily: string) {
  return document({
    defaultTheme: "base",
    defaultPageSize: { width: 480, height: 270 },
    themes: {
      base: theme({
        colors: { bg: "#FFFFFF", ink: "#111827" },
        fonts: { sans: [fontFamily] },
        textStyles: {
          title: { fontRole: "sans", size: 20, weight: 700, leading: 26, color: "ink" },
        },
        tableStyles: {},
      }),
    },
    pages: [
      page({
        id: "slide1",
        size: { width: 480, height: 270 },
        root: box(
          { padding: 12 },
          stack({ gap: 8 }, [
            box({ id: "hero", width: 320, height: 48, child: text("title", "Direct Forward") }),
            box({
              id: "imgA",
              width: 24,
              height: 24,
              child: image("logoFile", { width: 20, height: 20 }),
            }),
            box({
              id: "imgB",
              width: 24,
              height: 24,
              child: image("logoBytes", { width: 20, height: 20 }),
            }),
          ]),
        ),
      }),
    ],
  });
}

function makeDoc() {
  return document({
    defaultTheme: "base",
    defaultPageSize: { width: 480, height: 270 },
    themes: {
      base: theme({
        colors: { bg: "#FFFFFF", ink: "#111827" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "ink" },
        },
        tableStyles: {},
      }),
    },
    pages: [
      page({
        id: "slide1",
        size: { width: 480, height: 270 },
        root: box({
          id: "hero",
          width: 320,
          height: 80,
          padding: 12,
          child: text("title", "Single Pass"),
        }),
      }),
    ],
  });
}

function makeToneWav(sampleRate: number, durationSec: number): Uint8Array {
  const frames = Math.round(sampleRate * durationSec);
  const samples = new Float32Array(frames);
  const amp = 10 ** (-20 / 20) * Math.SQRT2;
  for (let i = 0; i < frames; i += 1) {
    samples[i] = Math.sin((2 * Math.PI * 440 * i) / sampleRate) * amp;
  }
  return encodeWavPcm16(samples, sampleRate, 1);
}

beforeEach(() => {
  resetCounts();
});

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

describe("Scenario 10: Single-pass normalization & timeline analysis in renderVideo()", () => {
  it("does not import solveVideoTimeline in render.ts or preflight.ts", () => {
    const renderSrc = readFileSync(resolve(REPO_ROOT, "ts/src/node/video/render.ts"), "utf8");
    const preflightSrc = readFileSync(resolve(REPO_ROOT, "ts/src/node/video/preflight.ts"), "utf8");
    expect(renderSrc).not.toMatch(/\bsolveVideoTimeline\b/);
    expect(preflightSrc).not.toMatch(/\bsolveVideoTimeline\b/);
  });

  it("runs normalizeStoryboardSpec, resolveNormalizedStoryboard, and analyzeResolvedVideoTimeline exactly once in silent durationSec mode", async () => {
    const dir = makeTempDir("f10-single-pass-silent-");
    const sb = storyboard({
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Single pass durationSec mode.",
              durationSec: 0.7,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.25 }],
            }),
          ],
        }),
      ],
    });

    resetCounts();
    const res = await renderVideo(makeDoc(), sb, {
      outputPath: join(dir, "silent.mp4"),
      srtPath: join(dir, "silent.srt"),
      quality: "draft",
      workers: 1,
    });

    expect(res.loudness.normalizationType).toBe("silent");
    expect(res.checkResult.audio?.stats).toEqual({ totalBeats: 1, audioBeats: 0, silentBeats: 1 });
    expect(res.captionCueCount).toBe(1);
    expect(counts.normalizeStoryboardSpec).toBe(1);
    expect(counts.resolveNormalizedStoryboard).toBe(1);
    expect(counts.resolveStoryboard).toBe(0);
    expect(counts.analyzeResolvedVideoTimeline).toBe(1);
    expect(counts.solveVideoTimeline).toBe(0);
  }, 20_000);

  it("runs normalizeStoryboardSpec, resolveNormalizedStoryboard, and analyzeResolvedVideoTimeline exactly once in audioFile mode", async () => {
    const dir = makeTempDir("f10-single-pass-audio-");
    writeFileSync(join(dir, "b0.wav"), makeToneWav(24_000, 0.7));

    const sb = storyboard({
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Single pass local WAV mode.",
              audioFile: "b0.wav",
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.25 }],
            }),
          ],
        }),
      ],
    });

    resetCounts();
    const res = await renderVideo(makeDoc(), sb, {
      outputPath: join(dir, "audio.mp4"),
      srtPath: join(dir, "audio.srt"),
      baseDir: dir,
      quality: "draft",
      workers: 1,
    });

    expect(res.checkResult.audio?.stats).toEqual({ totalBeats: 1, audioBeats: 1, silentBeats: 0 });
    expect(res.captionCueCount).toBe(1);
    expect(counts.normalizeStoryboardSpec).toBe(1);
    expect(counts.resolveNormalizedStoryboard).toBe(1);
    expect(counts.resolveStoryboard).toBe(0);
    expect(counts.analyzeResolvedVideoTimeline).toBe(1);
    expect(counts.solveVideoTimeline).toBe(0);
    expect(counts.snapshotFontSet).toBe(0);
    expect(counts.snapshotImageAssets).toBe(0);
  }, 20_000);

  it("forwards BuiltDocument fonts/assets directly with zero snapshot calls, snapshots caller handles once synchronously after compile, and preserves fail-fast HANDLE_DISPOSED", async () => {
    initNode();
    const dir = makeTempDir("f10-direct-forward-");
    const fontsDir = join(dir, "fonts");
    mkdirSync(fontsDir, { recursive: true });
    copyFileSync(
      resolve(REPO_ROOT, "examples/meridian-grid-zh/fonts/NotoSansCJKsc-VF.ttf"),
      join(fontsDir, "NotoSansCJKsc-VF.ttf"),
    );
    writeFileSync(join(dir, "logo.png"), VALID_PNG_1X1);

    const paddedPng = new Uint8Array(VALID_PNG_1X1.byteLength + 12);
    paddedPng.set(VALID_PNG_1X1, 5);
    const offsetPng = paddedPng.subarray(5, 5 + VALID_PNG_1X1.byteLength);

    const sb = storyboard({
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              durationSec: 0.4,
              pauseAfter: 0.1,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.25 }],
            }),
          ],
        }),
      ],
    });

    // 1. Pure BuiltDocument (assetFile + non-zero-offset assetBytes + fontDir + bundledLatin: false) across workers: 2 -> 0 snapshots.
    const pureBuilt = builtDocument({
      spec: makeImageDoc("Noto Sans CJK SC"),
      assets: { logoFile: assetFile("logo.png"), logoBytes: assetBytes(offsetPng) },
      fonts: [fontDir("fonts")],
      bundledLatin: false,
    });
    resetCounts();
    const pureRes = await renderVideo(pureBuilt, sb, {
      outputPath: join(dir, "pure-built.mp4"),
      baseDir: dir,
      quality: "draft",
      workers: 2,
    });
    expect(pureRes.workers).toBe(2);
    expect(pureRes.byteLength).toBeGreaterThan(500);
    expect(counts.snapshotFontSet).toBe(0);
    expect(counts.snapshotImageAssets).toBe(0);

    // 2. Valid mixed pair: BuiltDocument.assets + options.fonts -> 1 font snapshot, 0 image snapshots.
    const callerFonts1 = FontSet.withBundledLatin();
    try {
      const mixedAssetsBuilt = builtDocument({
        spec: makeImageDoc("Instrument Sans"),
        assets: { logoFile: assetFile("logo.png"), logoBytes: assetBytes(offsetPng) },
      });
      resetCounts();
      const mixedRes1 = await renderVideo(mixedAssetsBuilt, sb, {
        outputPath: join(dir, "mixed-assets-fonts.mp4"),
        baseDir: dir,
        quality: "draft",
        workers: 2,
        fonts: callerFonts1,
        onRenderProgress: (ev) => {
          // Disposing caller handles during preflight progress proves snapshot completed synchronously after compile.
          if (ev.phase === "preflight" && ev.status === "started") {
            callerFonts1.dispose();
          }
        },
      });
      expect(mixedRes1.workers).toBe(2);
      expect(counts.snapshotFontSet).toBe(1);
      expect(counts.snapshotImageAssets).toBe(0);
    } finally {
      callerFonts1.dispose();
    }

    // 3. Valid mixed pair: BuiltDocument.fonts + options.images -> 0 font snapshots, 1 image snapshot.
    const callerImages2 = new ImageAssets();
    callerImages2.insert("logoFile", VALID_PNG_1X1);
    callerImages2.insert("logoBytes", offsetPng);
    try {
      const mixedFontsBuilt = builtDocument({
        spec: makeImageDoc("Noto Sans CJK SC"),
        fonts: [fontDir("fonts")],
        bundledLatin: false,
      });
      resetCounts();
      const mixedRes2 = await renderVideo(mixedFontsBuilt, sb, {
        outputPath: join(dir, "mixed-fonts-images.mp4"),
        baseDir: dir,
        quality: "draft",
        workers: 2,
        images: callerImages2,
        onRenderProgress: (ev) => {
          if (ev.phase === "preflight" && ev.status === "started") {
            callerImages2.dispose();
          }
        },
      });
      expect(mixedRes2.workers).toBe(2);
      expect(counts.snapshotFontSet).toBe(0);
      expect(counts.snapshotImageAssets).toBe(1);
    } finally {
      callerImages2.dispose();
    }

    // 4. Failed compilation with live caller handles avoids wasted WASM snapshots.
    const liveFonts = FontSet.withBundledLatin();
    const emptyImages = new ImageAssets();
    try {
      resetCounts();
      await expect(
        renderVideo(makeImageDoc("Instrument Sans"), sb, {
          outputPath: join(dir, "compile-fail.mp4"),
          quality: "draft",
          fonts: liveFonts,
          images: emptyImages,
        }),
      ).rejects.toMatchObject({ name: "F10Error", code: "UNKNOWN_IMAGE_ASSET" });
      expect(counts.snapshotFontSet).toBe(0);
      expect(counts.snapshotImageAssets).toBe(0);
    } finally {
      emptyImages.dispose();
      liveFonts.dispose();
    }

    // 5. Disposed caller handles fail fast with HANDLE_DISPOSED BEFORE conflict, directory, or abort checks, with 0 snapshots.
    const disposedFonts = FontSet.withBundledLatin();
    disposedFonts.dispose();
    const disposedImages = new ImageAssets();
    disposedImages.dispose();
    const preAborted = new AbortController();
    preAborted.abort(new Error("aborted"));
    const existingDir = join(dir, "existing-out-dir");
    mkdirSync(existingDir, { recursive: true });

    resetCounts();
    await expect(
      renderVideo(pureBuilt, sb, {
        outputPath: existingDir,
        fonts: disposedFonts,
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });

    await expect(
      renderVideo(pureBuilt, sb, {
        outputPath: existingDir,
        images: disposedImages,
        signal: preAborted.signal,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });
    expect(counts.snapshotFontSet).toBe(0);
    expect(counts.snapshotImageAssets).toBe(0);
  }, 30_000);

  it("snapshots BuiltDocument assetBytes and assetFile buffers into tight standalone Uint8Array copies before onRenderProgress under workers: 2", async () => {
    initNode();
    const dir = makeTempDir("f10-tight-built-snapshot-");
    writeFileSync(join(dir, "logo.png"), VALID_PNG_1X1);

    const fontDiskBytes = readFileSync(
      resolve(REPO_ROOT, "examples/meridian-grid-zh/fonts/NotoSansCJKsc-VF.ttf"),
    );
    const fontBacking = new Uint8Array(fontDiskBytes.byteLength + 16_384);
    fontBacking.set(fontDiskBytes, 4096);
    const fontSubarray = fontBacking.subarray(4096, 4096 + fontDiskBytes.byteLength);

    const imageBacking = new Uint8Array(65_536);
    imageBacking.set(VALID_PNG_1X1, 1024);
    const imageSubarray = imageBacking.subarray(1024, 1024 + VALID_PNG_1X1.byteLength);

    const built = builtDocument({
      spec: makeImageDoc("Noto Sans CJK SC"),
      assets: {
        logoFile: assetFile("logo.png"),
        logoBytes: assetBytes(imageSubarray),
      },
      fonts: [assetBytes(fontSubarray)],
      bundledLatin: false,
    });

    const sb = storyboard({
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              durationSec: 0.4,
              pauseAfter: 0.1,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.25 }],
            }),
          ],
        }),
      ],
    });

    let mutatedInProgress = false;
    resetCounts();
    const res = await renderVideo(built, sb, {
      outputPath: join(dir, "isolated-built.mp4"),
      baseDir: dir,
      quality: "draft",
      workers: 2,
      onRenderProgress: (ev) => {
        if (ev.phase === "preflight" && ev.status === "started") {
          imageBacking.fill(0);
          structuredClone(imageBacking.buffer, { transfer: [imageBacking.buffer] });
          fontBacking.fill(0);
          mutatedInProgress = true;
        }
      },
    });

    expect(mutatedInProgress).toBe(true);
    expect(imageBacking.buffer.detached).toBe(true);
    expect(fontSubarray.every((b) => b === 0)).toBe(true);
    expect(res.workers).toBe(2);
    expect(res.byteLength).toBeGreaterThan(500);
    expect(counts.snapshotFontSet).toBe(0);
    expect(counts.snapshotImageAssets).toBe(0);

    expect(counts.poolCalls).toHaveLength(1);
    const poolCall = counts.poolCalls[0];
    expect(poolCall).toBeDefined();
    if (poolCall !== undefined) {
      expect(poolCall.fontBlobs).toHaveLength(1);
      for (const blob of poolCall.fontBlobs) {
        expect(Buffer.isBuffer(blob)).toBe(false);
        expect(blob.byteOffset).toBe(0);
        expect(blob.byteLength).toBe(fontDiskBytes.byteLength);
        expect(blob.buffer.byteLength).toBe(blob.byteLength);
        expect(blob.buffer).not.toBe(fontBacking.buffer);
      }

      expect(poolCall.imageEntries).toHaveLength(2);
      for (const [, bytes] of poolCall.imageEntries) {
        expect(Buffer.isBuffer(bytes)).toBe(false);
        expect(bytes.byteOffset).toBe(0);
        expect(bytes.byteLength).toBe(VALID_PNG_1X1.byteLength);
        expect(bytes.buffer.byteLength).toBe(bytes.byteLength);
        expect(bytes.buffer).not.toBe(imageBacking.buffer);
      }
    }
  }, 30_000);
});
