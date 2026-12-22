import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { afterEach, describe, expect, it } from "vitest";

import {
  FontSet,
  ImageAssets,
  assetFile,
  box,
  builtDocument,
  chart,
  diagram,
  document,
  edge,
  image,
  page,
  port,
  row,
  stack,
  text,
  theme,
  timelineBars,
} from "../../src/index.js";
import { compile } from "../../src/node/index.js";
import { checkVideo } from "../../src/node/video/check.js";
import { deriveDefaultVideoConfig, selectReferencePageSize } from "../../src/node/video/config.js";
import { isVideoError } from "../../src/node/video/errors.js";
import { renderVideo } from "../../src/node/video/render.js";
import type { VideoRenderProgressEvent } from "../../src/node/video/render.js";
import { encodeWavPcm16 } from "../../src/node/video/wav.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { formatSrt, formatVtt } from "../../src/video/sidecar.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const tempDirs: string[] = [];

function makeSizedPagesDoc(pages: readonly { id: string; width: number; height: number }[]) {
  const t = theme({
    colors: { bg: "#FFFFFF", ink: "#111827" },
    fonts: { sans: ["Instrument Sans"] },
    textStyles: {
      title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "ink" },
    },
    tableStyles: {},
  });
  return document({
    defaultPageSize: { width: pages[0]?.width ?? 960, height: pages[0]?.height ?? 540 },
    themes: { light: t },
    defaultTheme: "light",
    pages: pages.map((p) =>
      page(
        { id: p.id, size: { width: p.width, height: p.height }, fill: "bg" },
        box({ padding: 24 }, text("title", `Page ${p.id}`, { id: `title-${p.id}` })),
      ),
    ),
  });
}

function makeSimpleAspectStoryboard(pageId: string) {
  return storyboard({
    scenes: [
      scene({
        pageId,
        beats: [
          beat({
            id: "b0",
            caption: "Derived dimensions check.",
            durationSec: 0.5,
            pauseAfter: 0.1,
            actions: [{ effect: "reveal", target: target.node(`title-${pageId}`) }],
          }),
        ],
      }),
    ],
  });
}

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

async function withIsolatedTmpDir<T>(fn: (isolatedTmp: string) => Promise<T>): Promise<T> {
  const isolatedTmp = makeTempDir("f10-isolated-tmp-");
  const prevTmpDir = process.env.TMPDIR;
  process.env.TMPDIR = isolatedTmp;
  try {
    return await fn(isolatedTmp);
  } finally {
    if (prevTmpDir === undefined) {
      delete process.env.TMPDIR;
    } else {
      process.env.TMPDIR = prevTmpDir;
    }
  }
}

afterEach(() => {
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

function makeToneWav(sampleRate: number, durationSec: number, freqHz = 440): Uint8Array {
  const frames = Math.round(sampleRate * durationSec);
  const samples = new Float32Array(frames);
  const amp = 10 ** (-20 / 20) * Math.SQRT2;
  for (let i = 0; i < frames; i += 1) {
    samples[i] = Math.sin((2 * Math.PI * freqHz * i) / sampleRate) * amp;
  }
  return encodeWavPcm16(samples, sampleRate, 1);
}

function makeRichTheme() {
  return theme({
    colors: {
      bg: "#FFFFFF",
      surface: "#F3F4F6",
      ink: "#111827",
      muted: "#6B7280",
      border: "#D1D5DB",
      accent: "#0F766E",
      accent2: "#2563EB",
      neg: "#DC2626",
    },
    fonts: { sans: ["Instrument Sans"] },
    textStyles: {
      title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "ink" },
      body: { fontRole: "sans", size: 13, weight: 400, leading: 17, color: "ink" },
      caption: { fontRole: "sans", size: 11, weight: 500, leading: 14, color: "bg" },
    },
    tableStyles: {},
    chart: {
      fontRole: "sans",
      series: ["accent", "accent2"],
      actualColor: "accent",
      forecastColor: "accent2",
      positiveColor: "accent",
      negativeColor: "neg",
      mutedBarColor: "muted",
      axisColor: "ink",
      gridColor: "border",
      labelColor: "ink",
      mutedLabelColor: "muted",
      forecastZoneFill: "surface",
      legendCardFill: "bg",
      legendCardBorder: "border",
      calloutFill: "surface",
      referenceLineColor: "muted",
      markerHaloColor: "bg",
      compactThresholds: { narrowWidth: 260, shortHeight: 150 },
      minPlotSize: { width: 80, height: 50 },
      typography: {
        regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
        compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
      },
    },
  });
}

function makeSimpleDoc(opts?: { readonly overflow?: boolean; readonly withCaptionSlot?: boolean }) {
  return document({
    defaultTheme: "base",
    defaultPageSize: { width: 480, height: 270 },
    themes: { base: makeRichTheme() },
    pages: [
      page({
        id: "slide1",
        size: { width: 480, height: 270 },
        root:
          opts?.overflow === true
            ? box({
                id: "hero",
                width: 30,
                height: 10,
                child: text(
                  "body",
                  "This overflowing text definitely exceeds a 30x10pt container.",
                ),
              })
            : opts?.withCaptionSlot === true
              ? box(
                  { padding: 12 },
                  stack({ gap: 12 }, [
                    box({
                      id: "hero",
                      width: 320,
                      height: 60,
                      padding: 10,
                      child: text("title", "Structured Video"),
                    }),
                    box({
                      id: "bad-slot",
                      width: 200,
                      height: 40,
                      child: stack({ gap: 2 }, [text("body", "Nested")]),
                    }),
                    box({
                      id: "cap-slot",
                      width: 220,
                      height: 36,
                      fill: "ink",
                      padding: [4, 8],
                      align: "stretch",
                      valign: "center",
                      child: text("caption", "", { align: "center" }),
                    }),
                  ]),
                )
              : box({
                  id: "hero",
                  width: 320,
                  height: 80,
                  padding: 12,
                  child: text("title", "Structured Video"),
                }),
      }),
    ],
  });
}

describe("Scenario 5: End-to-end renderVideo() with WAV mastering, animations, transitions, page-level spotlight, and sidecars", () => {
  it("renders a 2-scene BuiltDocument (assetFile + CONNECTOR_COLLISION warning + revealChart/reveal/highlight + fade) with atomic .srt/.vtt and zero temp leaks", async () => {
    const workDir = makeTempDir("f10-render-s5-");
    const outDir = join(workDir, "out");
    writeFileSync(join(workDir, "logo.png"), VALID_PNG_1X1);
    writeFileSync(join(workDir, "b1.wav"), makeToneWav(24_000, 1.0, 440));
    writeFileSync(join(workDir, "b2.wav"), makeToneWav(24_000, 1.0, 554));

    const built = builtDocument({
      spec: document({
        defaultTheme: "base",
        defaultPageSize: { width: 480, height: 270 },
        themes: { base: makeRichTheme() },
        pages: [
          page({
            id: "intro",
            size: { width: 480, height: 270 },
            root: box(
              { padding: 16 },
              stack({ gap: 10 }, [
                row({ gap: 10 }, [
                  box({
                    id: "logoBox",
                    width: 32,
                    height: 32,
                    child: image("logo", { width: 32, height: 32 }),
                  }),
                  box({
                    id: "headline",
                    width: 320,
                    height: 32,
                    child: text("title", "Quarterly Revenue"),
                  }),
                ]),
                // Diagram with an obstacle directly between A and C to trigger advisory CONNECTOR_COLLISION
                diagram(
                  {
                    id: "flowDiag",
                    connectors: [
                      edge({
                        from: port("a", "right"),
                        to: port("c", "left"),
                        stroke: { weight: 1.5, color: "accent" },
                      }),
                    ],
                  },
                  row({ gap: 20 }, [
                    box({
                      anchor: "a",
                      width: 60,
                      height: 40,
                      fill: "surface",
                      child: text("body", "A"),
                    }),
                    box({
                      id: "obstacle",
                      width: 60,
                      height: 40,
                      fill: "surface",
                      child: text("body", "Mid"),
                    }),
                    box({
                      anchor: "c",
                      width: 60,
                      height: 40,
                      fill: "surface",
                      child: text("body", "C"),
                    }),
                  ]),
                ),
              ]),
            ),
          }),
          page({
            id: "growth",
            size: { width: 480, height: 270 },
            root: box(
              { padding: 16 },
              stack({ gap: 8 }, [
                box({
                  id: "chartTitle",
                  width: 320,
                  height: 30,
                  child: text("title", "Annual Trajectory"),
                }),
                box({
                  width: 420,
                  height: 140,
                  child: chart(
                    timelineBars({
                      categories: ["2023", "2024", "2025"],
                      values: [120, 165, 210],
                    }),
                    { id: "revChart" },
                  ),
                }),
              ]),
            ),
          }),
        ],
      }),
      assets: { logo: assetFile("logo.png") },
    });

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "intro",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [
            beat({
              id: "b1",
              caption: "Quarterly revenue architecture overview.",
              audioFile: "b1.wav",
              pauseAfter: 0.3,
              actions: [
                { effect: "reveal", target: target.node("headline"), durationSec: 0.3 },
                { effect: "emphasisBox", target: target.node("logoBox") },
              ],
            }),
          ],
        }),
        scene({
          pageId: "growth",
          beats: [
            beat({
              id: "b2",
              caption: "Annual trajectory climbed to two hundred ten.",
              audioFile: "b2.wav",
              pauseAfter: 0.2,
              actions: [
                { effect: "revealChart", target: target.node("revChart"), durationSec: 0.4 },
              ],
            }),
            beat({
              id: "b3",
              say: "",
              durationSec: 0.4,
              pauseAfter: 0.1,
              actions: [{ effect: "highlight", target: target.bar("revChart", 2) }],
            }),
          ],
        }),
      ],
    });

    const events: VideoRenderProgressEvent[] = [];

    const result = await withIsolatedTmpDir(async (isolatedTmp) => {
      const res = await renderVideo(built, sb, {
        outputPath: join(outDir, "nested", "deck.mp4"),
        srtPath: join(outDir, "subs", "deck.srt"),
        vttPath: join(outDir, "subs", "deck.vtt"),
        baseDir: workDir,
        offline: true,
        video: { widthPx: 320, heightPx: 180, fps: 15 },
        quality: "final",
        workers: 2,
        maxInFlight: 4,
        onRenderProgress: (ev) => {
          events.push(ev);
        },
      });
      // Verify zero leftover f10-video-* temp dirs in isolated TMPDIR
      expect(readdirSync(isolatedTmp)).toEqual([]);
      return res;
    });

    // Advisory CONNECTOR_COLLISION must NOT block renderVideo
    expect(result.checkResult.hasErrors).toBe(false);
    expect(
      result.checkResult.spatialDiagnostics.some((d) => d.code === "CONNECTOR_COLLISION"),
    ).toBe(true);
    expect(result.durationSource).toBe("audio");
    expect(result.captionCueCount).toBe(2);
    expect(result.checkResult.captionCues).toHaveLength(2);
    expect(formatSrt(result.checkResult.captionCues ?? [])).toContain(
      "Quarterly revenue architecture overview.",
    );
    expect(formatVtt(result.checkResult.captionCues ?? [])).toContain(
      "Quarterly revenue architecture overview.",
    );
    expect(result.quality).toBe("final");
    expect(result.workers).toBe(2);
    expect(result.maxInFlight).toBe(4);
    expect(result.byteLength).toBeGreaterThan(1_000);
    expect(Object.hasOwn(result, "srtPath")).toBe(true);
    expect(Object.hasOwn(result, "vttPath")).toBe(true);
    expect(["linear", "dynamic"]).toContain(result.loudness.normalizationType);
    if (result.loudness.outputLufs !== null) {
      expect(result.loudness.outputLufs).toBeGreaterThan(-17.5);
      expect(result.loudness.outputLufs).toBeLessThan(-14.5);
    }

    // Verify progress phases occurred in order
    expect(events.some((e) => e.phase === "preflight" && e.status === "started")).toBe(true);
    expect(events.some((e) => e.phase === "preflight" && e.status === "completed")).toBe(true);
    expect(events.some((e) => e.phase === "audio" && e.status === "completed")).toBe(true);
    expect(events.some((e) => e.phase === "raster" && e.writtenFrames === result.totalFrames)).toBe(
      true,
    );
    expect(events.some((e) => e.phase === "mux" && e.status === "completed")).toBe(true);

    // Verify MP4 via ffprobe + pure-JS +faststart box walker
    assertFaststartMoovBeforeMdat(result.outputPath);
    const probe = await probeMp4(result.outputPath);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(320);
    expect(probe.video.height).toBe(180);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.avgFrameRate).toBe("15/1");
    expect(probe.video.nbReadFrames).toBe(result.totalFrames);
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.video.colorRange).toBe("tv");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    // Verify atomic sidecars written and matching captions (default 42-col wrap on beat 2)
    const srtText = readFileSync(result.srtPath ?? "", "utf8");
    const vttText = readFileSync(result.vttPath ?? "", "utf8");
    expect(srtText).toContain("Quarterly revenue architecture overview.");
    expect(srtText).toContain("Annual trajectory climbed to two hundred\nten.");
    expect(vttText.startsWith("WEBVTT\n")).toBe(true);
    expect(vttText).toContain("Quarterly revenue architecture overview.");
    expect(vttText).toContain("Annual trajectory climbed to two hundred\nten.");

    // Verify zero leftover .tmp.* sibling files
    expect(readdirSync(join(outDir, "nested"))).toEqual(["deck.mp4"]);
    expect(readdirSync(join(outDir, "subs")).toSorted()).toEqual(["deck.srt", "deck.vtt"]);
  }, 20_000);

  it("supports quality: 'draft' default preset (720pDraft), vertical 9:16, and square 1:1 canvases", async () => {
    const dir = makeTempDir("f10-render-aspects-");
    const doc = makeSimpleDoc();
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Short check.",
              durationSec: 0.4,
              pauseAfter: 0.1,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.2 }],
            }),
          ],
        }),
      ],
    });

    // quality: "draft" without explicit video defaults to 720pDraft (1280x720@15)
    const draftRes = await renderVideo(doc, sb, {
      outputPath: join(dir, "draft-default.mp4"),
      quality: "draft",
      estimate: true,
      workers: 2,
    });
    expect(draftRes.video).toEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(Object.hasOwn(draftRes, "srtPath")).toBe(false);
    expect(Object.hasOwn(draftRes, "vttPath")).toBe(false);
    assertFaststartMoovBeforeMdat(draftRes.outputPath);
    const draftProbe = await probeMp4(draftRes.outputPath);
    expect(draftProbe.video.width).toBe(1280);
    expect(draftProbe.video.height).toBe(720);
    expect(draftProbe.video.rFrameRate).toBe("15/1");

    // 9:16 vertical & 1:1 square
    for (const [label, video] of [
      ["vertical", { widthPx: 180, heightPx: 320, fps: 15 }],
      ["square", { widthPx: 240, heightPx: 240, fps: 15 }],
    ] as const) {
      const res = await renderVideo(doc, sb, {
        outputPath: join(dir, `${label}.mp4`),
        video,
        quality: "draft",
        estimate: true,
        workers: 1,
      });
      assertFaststartMoovBeforeMdat(res.outputPath);
      const probe = await probeMp4(res.outputPath);
      expect(probe.video.width).toBe(video.widthPx);
      expect(probe.video.height).toBe(video.heightPx);
      expect(probe.video.nbReadFrames).toBe(res.totalFrames);
    }
  }, 20_000);
});

describe("Scenario 6 & 7: Pre-TTS gating (overflow, static target/action errors, odd width), --estimate / all-silent render, page-aspect defaults, validation, and failure cleanup", () => {
  it("blocks spatial OVERFLOW, odd widthPx, UNKNOWN_TARGET, and INCOMPATIBLE_ACTION_TARGET before creating output dirs or invoking TTS/FFmpeg", async () => {
    const dir = makeTempDir("f10-render-gate-");
    let ttsCalls = 0;
    const forbiddenTtsOptions = {
      apiKey: "sk-test",
      fetch: () => {
        ttsCalls += 1;
        return Promise.reject(new Error("TTS must not be invoked when pre-TTS gate blocks"));
      },
    };
    const ffmpegMarker = join(dir, "ffmpeg-was-invoked.marker");
    const spyFfmpeg = join(dir, "spy-ffmpeg.sh");
    writeFileSync(spyFfmpeg, `#!/bin/sh\necho invoked > "${ffmpegMarker}"\nexit 1\n`, "utf8");
    chmodSync(spyFfmpeg, 0o755);

    const slotDoc = makeSimpleDoc({ withCaptionSlot: true });

    const cleanSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Clean caption.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });

    // (a) Spatial OVERFLOW -> VIDEO_RENDER_BLOCKED, 0 TTS calls, 0 FFmpeg calls, output parent dir NOT created
    const overflowOutDir = join(dir, "never-created-overflow");
    try {
      await renderVideo(makeSimpleDoc({ overflow: true }), cleanSb, {
        outputPath: join(overflowOutDir, "out.mp4"),
        ttsOptions: forbiddenTtsOptions,
        ffmpegPath: spyFfmpeg,
      });
      throw new Error("expected VIDEO_RENDER_BLOCKED");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_RENDER_BLOCKED");
        expect(err.checkResult?.hasErrors).toBe(true);
        expect(err.checkResult?.durationSource).toBe("estimate");
        expect(Object.hasOwn(err.checkResult ?? {}, "audio")).toBe(false);
        expect(err.checkResult?.spatialDiagnostics.some((d) => d.code === "OVERFLOW")).toBe(true);
      }
    }
    expect(ttsCalls).toBe(0);
    expect(existsSync(ffmpegMarker)).toBe(false);
    expect(existsSync(overflowOutDir)).toBe(false);

    // (b) Odd widthPx: 1921 -> VIDEO_RENDER_BLOCKED, 0 TTS/FFmpeg calls, 0 parent dir
    const oddOutDir = join(dir, "never-created-odd");
    try {
      await renderVideo(makeSimpleDoc(), cleanSb, {
        outputPath: join(oddOutDir, "out.mp4"),
        video: { widthPx: 1921, heightPx: 1080, fps: 30 },
        ttsOptions: forbiddenTtsOptions,
        ffmpegPath: spyFfmpeg,
      });
      throw new Error("expected VIDEO_RENDER_BLOCKED");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_RENDER_BLOCKED");
        expect(
          err.checkResult?.videoReport.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG"),
        ).toBe(true);
      }
    }
    expect(ttsCalls).toBe(0);
    expect(existsSync(ffmpegMarker)).toBe(false);
    expect(existsSync(oddOutDir)).toBe(false);

    // (c) Static UNKNOWN_TARGET -> VIDEO_RENDER_BLOCKED before TTS/FFmpeg (WITHOUT estimate: true!)
    const badTargetSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Bad target.",
              actions: [{ effect: "reveal", target: target.node("doesNotExist") }],
            }),
          ],
        }),
      ],
    });
    const temporalOutDir = join(dir, "never-created-temporal");
    try {
      await renderVideo(slotDoc, badTargetSb, {
        outputPath: join(temporalOutDir, "out.mp4"),
        ttsOptions: forbiddenTtsOptions,
        ffmpegPath: spyFfmpeg,
      });
      throw new Error("expected VIDEO_RENDER_BLOCKED");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_RENDER_BLOCKED");
        expect(
          err.checkResult?.videoReport.diagnostics.some((d) => d.code === "UNKNOWN_TARGET"),
        ).toBe(true);
      }
    }
    expect(ttsCalls).toBe(0);
    expect(existsSync(ffmpegMarker)).toBe(false);
    expect(existsSync(temporalOutDir)).toBe(false);

    // (d) Static INCOMPATIBLE_ACTION_TARGET (`draw` on a box node) -> VIDEO_RENDER_BLOCKED before TTS/FFmpeg
    const badActionSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Incompatible action target.",
              actions: [{ effect: "draw", target: target.node("bad-slot") }],
            }),
          ],
        }),
      ],
    });
    const badActionOutDir = join(dir, "never-created-bad-action");
    try {
      await renderVideo(slotDoc, badActionSb, {
        outputPath: join(badActionOutDir, "out.mp4"),
        ttsOptions: forbiddenTtsOptions,
        ffmpegPath: spyFfmpeg,
      });
      throw new Error("expected VIDEO_RENDER_BLOCKED");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_RENDER_BLOCKED");
        expect(
          err.checkResult?.videoReport.diagnostics.some(
            (d) => d.code === "INCOMPATIBLE_ACTION_TARGET" && d.target === "bad-slot",
          ),
        ).toBe(true);
      }
    }
    expect(ttsCalls).toBe(0);
    expect(existsSync(ffmpegMarker)).toBe(false);
    expect(existsSync(badActionOutDir)).toBe(false);

    // (g) Duplicate beat.id on raw JSON -> VIDEO_RENDER_BLOCKED (INVALID_BEAT_TIMING) before TTS/FFmpeg
    const dupBeatOutDir = join(dir, "never-created-dup-beat");
    try {
      await renderVideo(
        slotDoc,
        {
          voice: { provider: "openai", voiceId: "alloy" },
          scenes: [
            {
              pageId: "slide1",
              beats: [
                {
                  id: "dup-id",
                  caption: "First beat.",
                  actions: [{ effect: "reveal", target: target.node("hero") }],
                },
                {
                  id: "dup-id",
                  caption: "Second beat reusing id.",
                },
              ],
            },
          ],
        },
        {
          outputPath: join(dupBeatOutDir, "out.mp4"),
          ttsOptions: forbiddenTtsOptions,
          ffmpegPath: spyFfmpeg,
        },
      );
      throw new Error("expected VIDEO_RENDER_BLOCKED");
    } catch (err: unknown) {
      expect(isVideoError(err)).toBe(true);
      if (isVideoError(err)) {
        expect(err.code).toBe("VIDEO_RENDER_BLOCKED");
        expect(
          err.checkResult?.videoReport.diagnostics.some(
            (d) => d.code === "INVALID_BEAT_TIMING" && d.severity === "error",
          ),
        ).toBe(true);
      }
    }
    expect(ttsCalls).toBe(0);
    expect(existsSync(ffmpegMarker)).toBe(false);
    expect(existsSync(dupBeatOutDir)).toBe(false);
  });

  it("renders valid CFR silent-audio MP4s for both estimate: true and all-silent visual-only storyboards", async () => {
    const dir = makeTempDir("f10-render-silent-");
    const doc = makeSimpleDoc();

    // 1. estimate: true (voiced storyboard with zero WAVs/network)
    const voicedSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Estimated narration duration.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    const estRes = await renderVideo(doc, voicedSb, {
      outputPath: join(dir, "estimate.mp4"),
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      quality: "draft",
      estimate: true,
      workers: 1,
    });
    expect(estRes.durationSource).toBe("estimate");
    expect(estRes.loudness.normalizationType).toBe("silent");
    assertFaststartMoovBeforeMdat(estRes.outputPath);
    const estProbe = await probeMp4(estRes.outputPath);
    expect(estProbe.video.nbReadFrames).toBe(estRes.totalFrames);
    expect(estProbe.audio.codecName).toBe("aac");
    expect(estProbe.audio.sampleRate).toBe(48_000);
    expect(estProbe.audio.channels).toBe(2);

    // 2. All-silent visual-only storyboard (voice: undefined, say: "") without estimate
    const silentSb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              say: "",
              durationSec: 0.6,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.3 }],
            }),
          ],
        }),
      ],
    });
    const silentRes = await renderVideo(doc, silentSb, {
      outputPath: join(dir, "silent-only.mp4"),
      video: { widthPx: 240, heightPx: 136, fps: 15 },
      quality: "draft",
      workers: 1,
    });
    expect(silentRes.durationSource).toBe("audio");
    expect(silentRes.loudness.normalizationType).toBe("silent");
    assertFaststartMoovBeforeMdat(silentRes.outputPath);
    const silentProbe = await probeMp4(silentRes.outputPath);
    expect(silentProbe.video.nbReadFrames).toBe(silentRes.totalFrames);
    expect(silentProbe.audio.sampleRate).toBe(48_000);
    expect(silentProbe.audio.channels).toBe(2);
  }, 20_000);

  it("rejects colliding paths, existing directory targets, CompiledDocument, disposed handles, and invalid options upfront", async () => {
    const dir = makeTempDir("f10-render-validate-");
    const existingDir = join(dir, "existing-dir");
    mkdirSync(existingDir, { recursive: true });

    const doc = makeSimpleDoc();
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Hi",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });

    // Colliding paths
    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "same.mp4"),
        srtPath: join(dir, "./same.mp4"),
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "out.mp4"),
        srtPath: join(dir, "sub.txt"),
        vttPath: join(dir, "sub.txt"),
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // Existing directory target
    await expect(
      renderVideo(doc, sb, { outputPath: existingDir, estimate: true }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // Invalid sidecarOptions
    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "out.mp4"),
        sidecarOptions: { maxCharsPerLine: 2 },
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // offline + estimate
    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "out.mp4"),
        offline: true,
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // Non-boolean trim (including legacy trim option object {}) rejected strictly
    for (const badTrim of [{}, { silenceThresholdDbfs: -45 }, "true", 1]) {
      await expect(async () => {
        await Reflect.apply(renderVideo, undefined, [
          doc,
          sb,
          { outputPath: join(dir, "out.mp4"), estimate: true, trim: badTrim },
        ]);
      }).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    }

    // CompiledDocument rejected
    const compiled = compile(doc);
    try {
      await expect(async () => {
        await Reflect.apply(renderVideo, undefined, [
          compiled,
          sb,
          { outputPath: join(dir, "out.mp4"), estimate: true },
        ]);
      }).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    } finally {
      compiled.dispose();
    }

    // Disposed FontSet / ImageAssets -> HANDLE_DISPOSED
    const disposedFonts = FontSet.withBundledLatin();
    disposedFonts.dispose();
    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "out.mp4"),
        fonts: disposedFonts,
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });

    const disposedImages = new ImageAssets();
    disposedImages.dispose();
    await expect(
      renderVideo(doc, sb, {
        outputPath: join(dir, "out.mp4"),
        images: disposedImages,
        estimate: true,
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "HANDLE_DISPOSED" });

    // Combined non-empty BuiltDocument.assets + options.images -> INVALID_VALUE
    const liveImages = new ImageAssets();
    try {
      const builtWithAssets = builtDocument({
        spec: doc,
        assets: { extra: assetFile("missing.png") },
      });
      await expect(
        renderVideo(builtWithAssets, sb, {
          outputPath: join(dir, "out.mp4"),
          images: liveImages,
          estimate: true,
        }),
      ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });
    } finally {
      liveImages.dispose();
    }
  });

  it("cleans up temp dirs and partial files on fake failing FFmpeg (root-cause FFMPEG_FAILED) and mid-render AbortSignal", async () => {
    const dir = makeTempDir("f10-render-cleanup-");
    const doc = makeSimpleDoc();
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Failure cleanup test.",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.8 }],
            }),
          ],
        }),
      ],
    });

    // 1. Fake failing FFmpeg (exit 42) -> root-cause FFMPEG_FAILED (NOT secondary WORKER_FAILED) + zero leftover files
    const fakeFfmpeg = join(dir, "fail-ffmpeg.sh");
    writeFileSync(fakeFfmpeg, `#!/bin/sh\necho "fatal encoder error" >&2\nexit 42\n`, "utf8");
    chmodSync(fakeFfmpeg, 0o755);

    const failOutDir = join(dir, "fail-out");

    await withIsolatedTmpDir(async (isolatedTmp) => {
      let caughtFail: unknown;
      try {
        await renderVideo(doc, sb, {
          outputPath: join(failOutDir, "broken.mp4"),
          srtPath: join(failOutDir, "broken.srt"),
          vttPath: join(failOutDir, "broken.vtt"),
          video: { widthPx: 320, heightPx: 180, fps: 15 },
          quality: "draft",
          workers: 2,
          estimate: true,
          ffmpegPath: fakeFfmpeg,
        });
      } catch (err: unknown) {
        caughtFail = err;
      }

      expect(isVideoError(caughtFail)).toBe(true);
      if (isVideoError(caughtFail)) {
        expect(caughtFail.code).toBe("FFMPEG_FAILED");
        expect(caughtFail.exitCode).toBe(42);
        expect(caughtFail.message).toContain("fatal encoder error");
      }
      expect(existsSync(join(failOutDir, "broken.mp4"))).toBe(false);
      expect(existsSync(join(failOutDir, "broken.srt"))).toBe(false);
      expect(existsSync(join(failOutDir, "broken.vtt"))).toBe(false);
      if (existsSync(failOutDir)) {
        expect(readdirSync(failOutDir)).toEqual([]);
      }
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });

    // 2. Mid-render AbortSignal -> WORKER_FAILED ("aborted by caller") + zero leftover temp/partial files
    const abortOutDir = join(dir, "abort-out");
    const abortController = new AbortController();

    await withIsolatedTmpDir(async (isolatedTmp) => {
      let caughtAbort: unknown;
      try {
        await renderVideo(doc, sb, {
          outputPath: join(abortOutDir, "aborted.mp4"),
          srtPath: join(abortOutDir, "aborted.srt"),
          video: { widthPx: 320, heightPx: 180, fps: 15 },
          quality: "draft",
          workers: 2,
          estimate: true,
          signal: abortController.signal,
          onRenderProgress: (ev) => {
            if (ev.phase === "raster" && ev.completedUnits >= 1) {
              abortController.abort(new Error("user pressed Ctrl-C"));
            }
          },
        });
      } catch (err: unknown) {
        caughtAbort = err;
      }

      expect(isVideoError(caughtAbort)).toBe(true);
      if (isVideoError(caughtAbort)) {
        expect(caughtAbort.code).toBe("WORKER_FAILED");
        expect(caughtAbort.message).toContain("aborted by caller");
      }
      expect(existsSync(join(abortOutDir, "aborted.mp4"))).toBe(false);
      expect(existsSync(join(abortOutDir, "aborted.srt"))).toBe(false);
      if (existsSync(abortOutDir)) {
        expect(readdirSync(abortOutDir)).toEqual([]);
      }
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });

    // 3. Premature stdin close + delayed exit 0 -> preserves root-cause FFMPEG_FAILED (never secondary WORKER_FAILED) + zero leftover files
    const closeStdinExit0 = join(dir, "close-stdin-exit0.sh");
    writeFileSync(closeStdinExit0, `#!/bin/sh\nexec <&-\nsleep 0.12\nexit 0\n`, "utf8");
    chmodSync(closeStdinExit0, 0o755);

    const exit0OutDir = join(dir, "exit0-out");
    await withIsolatedTmpDir(async (isolatedTmp) => {
      let caughtExit0: unknown;
      try {
        await renderVideo(doc, sb, {
          outputPath: join(exit0OutDir, "broken-exit0.mp4"),
          srtPath: join(exit0OutDir, "broken-exit0.srt"),
          video: { widthPx: 320, heightPx: 180, fps: 15 },
          quality: "draft",
          workers: 2,
          estimate: true,
          ffmpegPath: closeStdinExit0,
        });
      } catch (err: unknown) {
        caughtExit0 = err;
      }

      expect(isVideoError(caughtExit0)).toBe(true);
      if (isVideoError(caughtExit0)) {
        expect(caughtExit0.code).toBe("FFMPEG_FAILED");
        expect(caughtExit0.exitCode).toBe(0);
      }
      expect(existsSync(join(exit0OutDir, "broken-exit0.mp4"))).toBe(false);
      expect(existsSync(join(exit0OutDir, "broken-exit0.srt"))).toBe(false);
      if (existsSync(exit0OutDir)) {
        expect(readdirSync(exit0OutDir)).toEqual([]);
      }
      expect(readdirSync(isolatedTmp)).toEqual([]);
    });
  }, 20_000);

  it("derives page-aspect default video dimensions in deriveDefaultVideoConfig, checkVideo, and renderVideo (Scenarios 2 & 3)", async () => {
    // 1. Direct unit checks across standard, international, and extreme aspect ratios
    expect(deriveDefaultVideoConfig({ width: 612, height: 792 }, "final")).toEqual({
      widthPx: 1080,
      heightPx: 1398,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 612, height: 792 }, "draft")).toEqual({
      widthPx: 720,
      heightPx: 932,
      fps: 15,
    });
    expect(deriveDefaultVideoConfig({ width: 540, height: 675 }, "final")).toEqual({
      widthPx: 1080,
      heightPx: 1350,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 540, height: 675 }, "draft")).toEqual({
      widthPx: 720,
      heightPx: 900,
      fps: 15,
    });
    expect(deriveDefaultVideoConfig({ width: 960, height: 540 }, "final")).toEqual({
      widthPx: 1920,
      heightPx: 1080,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 960, height: 540 }, "draft")).toEqual({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
    });
    expect(deriveDefaultVideoConfig({ width: 540, height: 960 }, "final")).toEqual({
      widthPx: 1080,
      heightPx: 1920,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 540, height: 540 }, "final")).toEqual({
      widthPx: 1080,
      heightPx: 1080,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 595.28, height: 841.89 }, "final")).toEqual({
      widthPx: 1080,
      heightPx: 1528,
      fps: 30,
    });
    expect(deriveDefaultVideoConfig({ width: 595.28, height: 841.89 }, "draft")).toEqual({
      widthPx: 720,
      heightPx: 1018,
      fps: 15,
    });

    // Extreme aspect ratio (1:25) clamped within <= 16_384px edge cap and <= 256 MiB byte cap
    for (const extremeSize of [
      { width: 100, height: 2500 },
      { width: 2500, height: 100 },
    ]) {
      for (const q of ["final", "draft"] as const) {
        const cfg = deriveDefaultVideoConfig(extremeSize, q);
        expect(cfg.widthPx % 2).toBe(0);
        expect(cfg.heightPx % 2).toBe(0);
        expect(cfg.widthPx).toBeGreaterThanOrEqual(2);
        expect(cfg.heightPx).toBeGreaterThanOrEqual(2);
        expect(cfg.widthPx).toBeLessThanOrEqual(16_384);
        expect(cfg.heightPx).toBeLessThanOrEqual(16_384);
        expect(cfg.widthPx * cfg.heightPx * 4).toBeLessThanOrEqual(256 * 1024 * 1024);
      }
    }

    // 2. selectReferencePageSize prefers first referenced scene's page size on mixed-size docs
    const mixedTargets = {
      pages: [
        { page: 1, pageId: "wide", size: { width: 960, height: 540 }, nodes: [], spans: [] },
        { page: 2, pageId: "letter", size: { width: 612, height: 792 }, nodes: [], spans: [] },
      ],
    };
    const sbLetterFirst = storyboard({
      scenes: [
        scene({ pageId: "letter", beats: [beat({ id: "b0", durationSec: 0.5 })] }),
        scene({ pageId: "wide", beats: [beat({ id: "b1", durationSec: 0.5 })] }),
      ],
    });
    expect(selectReferencePageSize(mixedTargets, sbLetterFirst)).toEqual({
      width: 612,
      height: 792,
    });
    const sbMissingPage = storyboard({
      scenes: [scene({ pageId: "nope", beats: [beat({ id: "b0", durationSec: 0.5 })] })],
    });
    expect(selectReferencePageSize(mixedTargets, sbMissingPage)).toEqual({
      width: 960,
      height: 540,
    });
    expect(selectReferencePageSize({ pages: [] }, sbMissingPage)).toBeUndefined();

    // 3. End-to-end checkVideo defaults for US Letter, 4:5, 16:9, and mixed-size documents
    const letterCheck = await checkVideo(
      makeSizedPagesDoc([{ id: "p", width: 612, height: 792 }]),
      makeSimpleAspectStoryboard("p"),
      { estimate: true },
    );
    expect(letterCheck.hasErrors).toBe(false);
    expect(letterCheck.videoReport.video).toEqual({ widthPx: 1080, heightPx: 1398, fps: 30 });

    const fourFiveDoc = makeSizedPagesDoc([{ id: "p", width: 540, height: 675 }]);
    const fourFiveCheck = await checkVideo(fourFiveDoc, makeSimpleAspectStoryboard("p"), {
      estimate: true,
    });
    expect(fourFiveCheck.hasErrors).toBe(false);
    expect(fourFiveCheck.videoReport.video).toEqual({ widthPx: 1080, heightPx: 1350, fps: 30 });

    const wideCheck = await checkVideo(
      makeSizedPagesDoc([{ id: "p", width: 960, height: 540 }]),
      makeSimpleAspectStoryboard("p"),
      { estimate: true },
    );
    expect(wideCheck.hasErrors).toBe(false);
    expect(wideCheck.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });

    const mixedDoc = makeSizedPagesDoc([
      { id: "wide", width: 960, height: 540 },
      { id: "letter", width: 612, height: 792 },
    ]);
    const mixedCheck = await checkVideo(mixedDoc, makeSimpleAspectStoryboard("letter"), {
      estimate: true,
    });
    expect(mixedCheck.hasErrors).toBe(false);
    expect(mixedCheck.videoReport.video).toEqual({ widthPx: 1080, heightPx: 1398, fps: 30 });

    // 4. End-to-end renderVideo draft derives 720x900 @ 15fps for 4:5 page; explicit video preserved under draft
    const dir = makeTempDir("f10-render-aspect-");
    const derivedDraftOut = join(dir, "four-five-draft.mp4");
    const derivedDraft = await renderVideo(fourFiveDoc, makeSimpleAspectStoryboard("p"), {
      outputPath: derivedDraftOut,
      quality: "draft",
      estimate: true,
      workers: 1,
    });
    expect(derivedDraft.video).toEqual({ widthPx: 720, heightPx: 900, fps: 15 });
    const draftProbe = await probeMp4(derivedDraftOut);
    expect(draftProbe.video.width).toBe(720);
    expect(draftProbe.video.height).toBe(900);

    const explicitDraftOut = join(dir, "explicit-draft.mp4");
    const explicitDraft = await renderVideo(fourFiveDoc, makeSimpleAspectStoryboard("p"), {
      outputPath: explicitDraftOut,
      video: { widthPx: 320, heightPx: 240, fps: 15 },
      quality: "draft",
      estimate: true,
      workers: 1,
    });
    expect(explicitDraft.video).toEqual({ widthPx: 320, heightPx: 240, fps: 15 });
    const explicitProbe = await probeMp4(explicitDraftOut);
    expect(explicitProbe.video.width).toBe(320);
    expect(explicitProbe.video.height).toBe(240);
  }, 30_000);

  it("supports renderVideo() music precedence, pre-TTS AUDIO_FILE_NOT_FOUND, music: false disable, and --estimate music-only MP4 rendering (Scenarios 2 & 4)", async () => {
    const dir = makeTempDir("f10-render-music-");
    const doc = makeSimpleDoc();
    const bedWavPath = join(dir, "bed.wav");
    writeFileSync(bedWavPath, makeToneWav(48_000, 1.5, 220));

    const sbWithMissingMusic = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      music: { file: "missing.mp3", duckDb: -12 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Background music check.",
              durationSec: 1.5,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });

    // 1. Missing storyboard music throws AUDIO_FILE_NOT_FOUND with 0 TTS calls
    let ttsCalls = 0;
    await expect(
      renderVideo(doc, sbWithMissingMusic, {
        outputPath: join(dir, "never.mp4"),
        baseDir: dir,
        quality: "draft",
        workers: 1,
        synthesizer: {
          synthesize: () => {
            ttsCalls += 1;
            return Promise.reject(new Error("TTS must not be called when music is missing"));
          },
        },
      }),
    ).rejects.toMatchObject({ name: "VideoError", code: "AUDIO_FILE_NOT_FOUND" });
    expect(ttsCalls).toBe(0);

    // 2. options.music without file when storyboard.music is unset -> F10Error("INVALID_VALUE")
    const sbNoMusic = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "No music in storyboard.",
              durationSec: 1.5,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    await expect(
      renderVideo(doc, sbNoMusic, {
        outputPath: join(dir, "never2.mp4"),
        baseDir: dir,
        estimate: true,
        music: { volumeDb: -18 },
      }),
    ).rejects.toMatchObject({ name: "F10Error", code: "INVALID_VALUE" });

    // 3. music: false disables missing storyboard.music and omits musicPath
    const mutedOut = join(dir, "muted.mp4");
    const mutedRes = await renderVideo(doc, sbWithMissingMusic, {
      outputPath: mutedOut,
      baseDir: dir,
      video: { widthPx: 320, heightPx: 180, fps: 15 },
      quality: "draft",
      estimate: true,
      music: false,
      workers: 1,
    });
    expect(Object.hasOwn(mutedRes, "musicPath")).toBe(false);
    expect(Object.hasOwn(mutedRes.checkResult, "musicPath")).toBe(false);
    expect(mutedRes.loudness.normalizationType).toBe("silent");

    // 4. estimate: true with active music bed (inheriting storyboard.music.file while overriding volumeDb)
    // emits non-silent, unducked music at ~ targetLufs + volumeDb (not boosted to -16 LUFS)
    const sbWithBed = storyboard({
      music: { file: "bed.wav", duckDb: -12, fadeInSec: 0.1, fadeOutSec: 0.1 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Estimate mode with ambient bed.",
              durationSec: 2.0,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    const musicOut = join(dir, "with-music.mp4");
    const musicRes = await renderVideo(doc, sbWithBed, {
      outputPath: musicOut,
      baseDir: dir,
      video: { widthPx: 320, heightPx: 180, fps: 15 },
      quality: "draft",
      estimate: true,
      music: { volumeDb: -14 },
      workers: 1,
    });
    expect(musicRes.musicPath).toBe(bedWavPath);
    expect(musicRes.checkResult.musicPath).toBe(bedWavPath);
    expect(["linear", "dynamic"]).toContain(musicRes.loudness.normalizationType);
    expect(musicRes.loudness.outputLufs).not.toBeNull();
    expect(musicRes.loudness.outputLufs ?? 0).toBeGreaterThan(-34);
    expect(musicRes.loudness.outputLufs ?? 0).toBeLessThan(-26);
    assertFaststartMoovBeforeMdat(musicOut);
    const musicProbe = await probeMp4(musicOut);
    expect(musicProbe.audio.codecName).toBe("aac");
    expect(musicProbe.audio.sampleRate).toBe(48_000);
    expect(musicProbe.audio.channels).toBe(2);
  }, 30_000);
});
