import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as BuildersModule from "../../src/video/builders.js";
import type * as ResolverModule from "../../src/video/resolver.js";
import type * as TimelineModule from "../../src/video/timeline.js";

const counts = vi.hoisted(() => ({
  normalizeStoryboardSpec: 0,
  resolveNormalizedStoryboard: 0,
  resolveStoryboard: 0,
  analyzeResolvedVideoTimeline: 0,
  analyzeVideoTimeline: 0,
  solveVideoTimeline: 0,
}));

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

vi.mock("../../src/video/resolver.js", async (importOriginal) => {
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

vi.mock("../../src/video/timeline.js", async (importOriginal) => {
  const actual = await importOriginal<typeof TimelineModule>();
  return {
    ...actual,
    analyzeResolvedVideoTimeline: (
      ...args: Parameters<typeof actual.analyzeResolvedVideoTimeline>
    ): ReturnType<typeof actual.analyzeResolvedVideoTimeline> => {
      counts.analyzeResolvedVideoTimeline += 1;
      return actual.analyzeResolvedVideoTimeline(...args);
    },
    analyzeVideoTimeline: (
      ...args: Parameters<typeof actual.analyzeVideoTimeline>
    ): ReturnType<typeof actual.analyzeVideoTimeline> => {
      counts.analyzeVideoTimeline += 1;
      return actual.analyzeVideoTimeline(...args);
    },
    solveVideoTimeline: (
      ...args: Parameters<typeof actual.solveVideoTimeline>
    ): ReturnType<typeof actual.solveVideoTimeline> => {
      counts.solveVideoTimeline += 1;
      return actual.solveVideoTimeline(...args);
    },
  };
});

import { box, document, page, text, theme } from "../../src/index.js";
import { renderVideo } from "../../src/node/video/render.js";
import { encodeWavPcm16 } from "../../src/node/video/wav.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";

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
  counts.analyzeVideoTimeline = 0;
  counts.solveVideoTimeline = 0;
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
  it("does not import solveVideoTimeline in render.ts", () => {
    const renderSrc = readFileSync(resolve(REPO_ROOT, "ts/src/node/video/render.ts"), "utf8");
    expect(renderSrc).not.toMatch(/\bsolveVideoTimeline\b/);
  });

  it("runs normalizeStoryboardSpec, resolveNormalizedStoryboard, and analyzeResolvedVideoTimeline exactly once in estimate mode", async () => {
    const dir = makeTempDir("f10-single-pass-est-");
    const sb = storyboard({
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Single pass estimate mode.",
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.25 }],
            }),
          ],
        }),
      ],
    });

    resetCounts();
    const res = await renderVideo(makeDoc(), sb, {
      outputPath: join(dir, "est.mp4"),
      srtPath: join(dir, "est.srt"),
      quality: "draft",
      estimate: true,
      workers: 1,
    });

    expect(res.durationSource).toBe("estimate");
    expect(res.captionCueCount).toBe(1);
    expect(counts.normalizeStoryboardSpec).toBe(1);
    expect(counts.resolveNormalizedStoryboard).toBe(1);
    expect(counts.resolveStoryboard).toBe(0);
    expect(counts.analyzeResolvedVideoTimeline).toBe(1);
    expect(counts.analyzeVideoTimeline).toBe(0);
    expect(counts.solveVideoTimeline).toBe(0);
  }, 20_000);

  it("runs normalizeStoryboardSpec, resolveNormalizedStoryboard, and analyzeResolvedVideoTimeline exactly once in audio mode", async () => {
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
              caption: "Single pass prerecorded audio mode.",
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
      offline: true,
      quality: "draft",
      workers: 1,
    });

    expect(res.durationSource).toBe("audio");
    expect(res.captionCueCount).toBe(1);
    expect(counts.normalizeStoryboardSpec).toBe(1);
    expect(counts.resolveNormalizedStoryboard).toBe(1);
    expect(counts.resolveStoryboard).toBe(0);
    expect(counts.analyzeResolvedVideoTimeline).toBe(1);
    expect(counts.analyzeVideoTimeline).toBe(0);
    expect(counts.solveVideoTimeline).toBe(0);
  }, 20_000);
});
