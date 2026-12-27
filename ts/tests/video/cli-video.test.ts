import { spawn } from "node:child_process";
import {
  chmodSync,
  existsSync,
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

import { afterEach, describe, expect, it, vi } from "vitest";

import {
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
import { CliUsageError, formatHelp, parseCliArgs } from "../../src/node/cli/args.js";
import { formatError } from "../../src/node/cli/format.js";
import { runCli } from "../../src/node/cli/index.js";
import type { CliIo, VideoCheckJsonOutput } from "../../src/node/cli/index.js";
import { VideoError } from "../../src/node/video/errors.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";
import { buildSyntheticCjkFont } from "../helpers/synthetic-cjk-font.js";
import { encodeWavPcm16 } from "./wav-helpers.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const tempDirs: string[] = [];

function makeTempDir(prefix: string): string {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  tempDirs.push(dir);
  return dir;
}

afterEach(() => {
  vi.restoreAllMocks();
  while (tempDirs.length > 0) {
    const dir = tempDirs.pop();
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
});

interface CaptureResult {
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}

async function captureCli(
  argv: readonly string[],
  opts: {
    readonly cwd: string;
    readonly stdin?: string;
    readonly stderrIsTty?: boolean;
    readonly env?: Readonly<Record<string, string | undefined>>;
    readonly signal?: AbortSignal;
  },
): Promise<CaptureResult> {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    cwd: opts.cwd,
    readStdin: () => Promise.resolve(opts.stdin ?? ""),
    writeStdout: (chunk: string) => {
      stdout += chunk;
    },
    writeStdoutBytes: () => undefined,
    writeStderr: (chunk: string) => {
      stderr += chunk;
    },
    ...(opts.stderrIsTty !== undefined ? { stderrIsTty: opts.stderrIsTty } : {}),
    ...(opts.env !== undefined ? { env: opts.env } : {}),
    ...(opts.signal !== undefined ? { signal: opts.signal } : {}),
  };
  const exitCode = await runCli(argv, io);
  return { exitCode, stdout, stderr };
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

function makeCliMusicStoryboard(opts?: {
  readonly musicFile?: string;
  readonly video?: { readonly widthPx: number; readonly heightPx: number; readonly fps: number };
}) {
  return storyboard({
    ...(opts?.video !== undefined ? { video: opts.video } : {}),
    ...(opts?.musicFile !== undefined ? { music: { file: opts.musicFile, duckDb: -12 } } : {}),
    scenes: [
      scene({
        pageId: "slide1",
        beats: [
          beat({
            id: "b0",
            caption: "CLI music test.",
            durationSec: 1.5,
            pauseAfter: 0.2,
            actions: [{ effect: "reveal", target: target.node("hero") }],
          }),
        ],
      }),
    ],
  });
}

function makeCleanSlides(opts?: {
  readonly overflow?: boolean;
  readonly extraUnusedId?: boolean;
  readonly pageSize?: { readonly width: number; readonly height: number };
}) {
  const baseTheme = theme({
    colors: { bg: "#FFFFFF", ink: "#111827" },
    fonts: { sans: ["Instrument Sans"] },
    textStyles: {
      body: { fontRole: "sans", size: 16, weight: 400, leading: 20, color: "ink" },
    },
    tableStyles: {},
  });

  const size = opts?.pageSize ?? { width: 960, height: 540 };
  const mainNode =
    opts?.overflow === true
      ? box({
          id: "hero",
          width: 40,
          height: 10,
          child: text(
            "body",
            "This intentionally overflowing paragraph will definitely not fit inside a 40x10pt container box.",
          ),
        })
      : box({
          id: "hero",
          width: Math.min(400, Math.max(40, size.width - 20)),
          height: Math.min(120, Math.max(30, size.height - 20)),
          child:
            opts?.extraUnusedId === true
              ? box({ id: "unusedBox", width: 200, height: 60, child: text("body", "Hello") })
              : text("body", "Hello structured video"),
        });

  return document({
    defaultTheme: "base",
    defaultPageSize: size,
    themes: { base: baseTheme },
    pages: [
      page({
        id: "slide1",
        size,
        root: mainNode,
      }),
    ],
  });
}

function isVideoCheckJsonOutput(value: unknown): value is VideoCheckJsonOutput {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return false;
  }
  const hasErrors: unknown = Reflect.get(value, "hasErrors");
  const spatial: unknown = Reflect.get(value, "spatial");
  const video: unknown = Reflect.get(value, "video");
  return (
    typeof hasErrors === "boolean" &&
    !Object.hasOwn(value, "durationSource") &&
    typeof spatial === "object" &&
    spatial !== null &&
    typeof video === "object" &&
    video !== null
  );
}

function parseJsonOutput(raw: string): VideoCheckJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isVideoCheckJsonOutput(parsed)) {
    throw new Error("expected VideoCheckJsonOutput");
  }
  return parsed;
}

describe("f10 video check CLI (trimmed flags, local beat WAV loading, FFmpeg-free, exit codes 0/1/2)", () => {
  it("routes help topics, verifies trimmed video-check help, and rejects invalid and removed CLI flags including --estimate and --offline with exit 2 (Scenario 8)", async () => {
    const dir = makeTempDir("f10-cli-vid-help-");

    expect(formatHelp("main")).toContain("video <subcommand>");
    expect(formatHelp("guide")).toContain("beat audio, captions, and video CLI");
    expect(formatHelp("guide")).not.toContain("TTS");
    expect(formatHelp("video")).toContain("check <slides> <storyboard>");
    expect(formatHelp("video")).toContain("render <slides> <storyboard> -o <path>");

    const checkHelp = formatHelp("video-check");
    for (const surviving of ["-f, --format <text|json>", "--font <path>", "-h, --help"]) {
      expect(checkHelp, `video-check help missing ${surviving}`).toContain(surviving);
    }
    for (const removed of [
      "--estimate",
      "--offline",
      "F10_TTS_CACHE_DIR",
      "--preset",
      "--width",
      "--height",
      "--fps",
      "--cache-dir",
      "--concurrency",
      "--warn-unreferenced-targets",
      "--music",
      "--no-music",
      "--music-volume",
      "--music-duck",
      "--music-fade-in",
      "--music-fade-out",
      "--music-offset",
      "--no-music-loop",
      "--font-dir",
      "--no-bundled-fonts",
      "--base-dir",
      "--wrappers",
      "--quiet",
    ]) {
      expect(checkHelp, `video-check help must omit ${removed}`).not.toContain(removed);
    }

    for (const args of [
      ["video"],
      ["video", "--help"],
      ["video", "-h"],
      ["--help", "video"],
      ["-h", "video"],
    ]) {
      const res = await captureCli(args, { cwd: dir });
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("video"));
      expect(res.stderr).toBe("");
    }

    for (const args of [
      ["video", "check", "--help"],
      ["video", "check", "-h"],
      ["video", "--help", "check"],
    ]) {
      const res = await captureCli(args, { cwd: dir });
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("video-check"));
      expect(res.stderr).toBe("");
    }

    // Usage errors & every removed video-check flag -> CliUsageError & exit 2
    for (const badArgs of [
      ["video", "unknown"],
      ["video", "-h", "unknown"],
      ["video", "-h", "check", "extra"],
      ["video", "check"],
      ["video", "check", "slides.json"],
      ["video", "check", "slides.json", "sb.json", "extra"],
      ["video", "check", "-", "-"],
      ["video", "check", "slides.json", "sb.json", "--estimate"],
      ["video", "check", "slides.json", "sb.json", "--offline"],
      ["video", "check", "slides.json", "sb.json", "--format", "xml"],
      // Removed flags
      ["video", "check", "slides.json", "sb.json", "--preset", "1080p"],
      ["video", "check", "slides.json", "sb.json", "--width", "1920"],
      ["video", "check", "slides.json", "sb.json", "--height", "1080"],
      ["video", "check", "slides.json", "sb.json", "--fps", "30"],
      ["video", "check", "slides.json", "sb.json", "--cache-dir", "cache"],
      ["video", "check", "slides.json", "sb.json", "--concurrency", "2"],
      ["video", "check", "slides.json", "sb.json", "--warn-unreferenced-targets"],
      ["video", "check", "slides.json", "sb.json", "--music", "bed.wav"],
      ["video", "check", "slides.json", "sb.json", "--no-music"],
      ["video", "check", "slides.json", "sb.json", "--music-volume", "-12"],
      ["video", "check", "slides.json", "sb.json", "--music-duck", "-8"],
      ["video", "check", "slides.json", "sb.json", "--music-fade-in", "0.5"],
      ["video", "check", "slides.json", "sb.json", "--music-fade-out", "1"],
      ["video", "check", "slides.json", "sb.json", "--music-offset", "0.5"],
      ["video", "check", "slides.json", "sb.json", "--no-music-loop"],
      ["video", "check", "slides.json", "sb.json", "--font-dir", "fonts"],
      ["video", "check", "slides.json", "sb.json", "--no-bundled-fonts"],
      ["video", "check", "slides.json", "sb.json", "--base-dir", "."],
      ["video", "check", "slides.json", "sb.json", "--wrappers"],
      ["video", "check", "slides.json", "sb.json", "-q"],
      ["video", "check", "slides.json", "sb.json", "--quiet"],
    ]) {
      expect(() => parseCliArgs(badArgs), badArgs.join(" ")).toThrowError(CliUsageError);
      const res = await captureCli(badArgs, { cwd: dir });
      expect(res.exitCode, badArgs.join(" ")).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }

    const helpUnknown = await captureCli(["video", "-h", "foo"], { cwd: dir });
    expect(helpUnknown.exitCode).toBe(2);
    expect(helpUnknown.stderr).toBe(
      'error: unknown video subcommand "foo" (expected "check" or "render")\n',
    );

    expect(formatError(new VideoError("VIDEO_ABORTED", "aborted"))).toBe(
      "error[VIDEO_ABORTED]: aborted\n",
    );
  });

  it("checks clean JSON, TS modules with storyboard.video presets, stdin, and unreferencedTargets (text & json, exit 0)", async () => {
    const dir = makeTempDir("f10-cli-vid-clean-");
    const slidesJsonPath = join(dir, "slides.json");
    const sbJsonPath = join(dir, "storyboard.json");
    const sbTsPath = join(dir, "storyboard.ts");

    writeFileSync(slidesJsonPath, JSON.stringify(makeCleanSlides()), "utf8");
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Welcome to our quarterly update.",
              durationSec: 2.0,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    const sbVertical = storyboard({
      video: "vertical1080p",
      scenes: sb.scenes,
    });
    writeFileSync(sbJsonPath, JSON.stringify(sb), "utf8");
    writeFileSync(sbTsPath, `export default () => (${JSON.stringify(sbVertical)});\n`, "utf8");

    // 1. Clean text output (passing Node's process.env directly)
    const textRun = await captureCli(["video", "check", "slides.json", "storyboard.json"], {
      cwd: dir,
      env: process.env,
    });
    expect(textRun.exitCode).toBe(0);
    expect(textRun.stderr).toBe("");
    expect(textRun.stdout).toContain("Video Audit [OK] 1920x1080 @ 30fps");
    expect(textRun.stdout).toContain("(duration 2.00s + pad ");

    // 2. Clean JSON with TS module declaring storyboard.video = "vertical1080p"
    const jsonRun = await captureCli(
      ["video", "check", "slides.json", "storyboard.ts", "-f", "json"],
      { cwd: dir },
    );
    expect(jsonRun.exitCode).toBe(0);
    expect(jsonRun.stderr).toBe("");
    expect(jsonRun.stdout.endsWith("\n")).toBe(true);
    const parsed = parseJsonOutput(jsonRun.stdout);
    expect(parsed.hasErrors).toBe(false);
    expect(parsed.video.video).toEqual({ widthPx: 1080, heightPx: 1920, fps: 30 });
    expect(parsed.audio).toEqual({ totalBeats: 1, audioBeats: 0, silentBeats: 1 });

    // 3. Stdin "-" for storyboard input
    const stdinRun = await captureCli(["video", "check", "slides.json", "-", "--format", "json"], {
      cwd: dir,
      stdin: JSON.stringify(sb),
    });
    expect(stdinRun.exitCode).toBe(0);
    expect(parseJsonOutput(stdinRun.stdout).hasErrors).toBe(false);

    // 4. Unused named nodes populate report.unreferencedTargets with 0 warnings
    const warnSlidesPath = join(dir, "slides-warn.json");
    writeFileSync(warnSlidesPath, JSON.stringify(makeCleanSlides({ extraUnusedId: true })), "utf8");
    const defaultUnusedRun = await captureCli(
      ["video", "check", "slides-warn.json", "storyboard.json", "-f", "json"],
      { cwd: dir },
    );
    expect(defaultUnusedRun.exitCode).toBe(0);
    const defaultUnusedJson = parseJsonOutput(defaultUnusedRun.stdout);
    expect(defaultUnusedJson.hasErrors).toBe(false);
    expect(defaultUnusedJson.video.warningCount).toBe(0);
    expect(defaultUnusedJson.video.unreferencedTargets).toEqual([
      { pageId: "slide1", nodeId: "unusedBox" },
    ]);
    expect(defaultUnusedJson.video.diagnostics.some((d) => d.code === "UNREFERENCED_TARGET")).toBe(
      false,
    );
  });

  it("loads local beat WAVs relative to storyboard dir, surfaces missing/corrupt WAV errors as exit 2 (Scenario 4), and reports caption-only MISSING_BEAT_DURATION as exit 1 (Scenario 5)", async () => {
    const root = makeTempDir("f10-cli-vid-dirs-");
    const slidesDir = join(root, "slides");
    const storyDir = join(root, "story");
    mkdirSync(slidesDir, { recursive: true });
    mkdirSync(storyDir, { recursive: true });

    // Slides with assetFile rooted in slidesDir
    writeFileSync(join(slidesDir, "icon.png"), VALID_PNG_1X1);
    const slidesBuilt = builtDocument({
      spec: document({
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
              width: 100,
              height: 100,
              child: image("icon", { width: 50, height: 50 }),
            }),
          }),
        ],
      }),
      assets: { icon: assetFile("icon.png") },
    });
    writeFileSync(join(slidesDir, "deck.json"), JSON.stringify(slidesBuilt), "utf8");

    // Storyboard with one local WAV beat rooted in storyDir + one timed silent beat
    writeFileSync(join(storyDir, "prerec.wav"), makeToneWav(24_000, 0.8));
    writeFileSync(join(storyDir, "corrupt.wav"), new TextEncoder().encode("not a wav"));
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Local WAV clip.",
              audioFile: "prerec.wav",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
            beat({ id: "b1", caption: "Silent timed beat.", durationSec: 1.2 }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "story.json"), JSON.stringify(sb), "utf8");

    // 1. Mixed local WAV + silent beat check (JSON & text)
    const okJsonRes = await captureCli(
      ["video", "check", "slides/deck.json", "story/story.json", "-f", "json"],
      { cwd: root },
    );
    expect(okJsonRes.exitCode, okJsonRes.stderr).toBe(0);
    expect(okJsonRes.stderr).toBe("");
    const parsed = parseJsonOutput(okJsonRes.stdout);
    expect(parsed.hasErrors).toBe(false);
    expect(parsed.audio).toEqual({ totalBeats: 2, audioBeats: 1, silentBeats: 1 });

    const okTextRes = await captureCli(["video", "check", "slides/deck.json", "story/story.json"], {
      cwd: root,
    });
    expect(okTextRes.exitCode, okTextRes.stderr).toBe(0);
    expect(okTextRes.stdout).toContain("(audio 0.80s + pad ");
    expect(okTextRes.stdout).toContain("(duration 1.20s + pad ");

    // 2. Scenario 4: missing beat WAV -> exit 2 with error[AUDIO_FILE_NOT_FOUND]
    const missingSb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b-miss",
              audioFile: "missing.wav",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "missing-wav.json"), JSON.stringify(missingSb), "utf8");
    const missingRes = await captureCli(
      ["video", "check", "slides/deck.json", "story/missing-wav.json"],
      { cwd: root },
    );
    expect(missingRes.exitCode).toBe(2);
    expect(missingRes.stdout).toBe("");
    expect(missingRes.stderr).toContain("error[AUDIO_FILE_NOT_FOUND]:");

    // 3. Scenario 4: corrupt beat WAV -> exit 2 with error[INVALID_WAV]
    const corruptSb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b-bad",
              audioFile: "corrupt.wav",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "corrupt-wav.json"), JSON.stringify(corruptSb), "utf8");
    const corruptRes = await captureCli(
      ["video", "check", "slides/deck.json", "story/corrupt-wav.json"],
      { cwd: root },
    );
    expect(corruptRes.exitCode).toBe(2);
    expect(corruptRes.stdout).toBe("");
    expect(corruptRes.stderr).toContain("error[INVALID_WAV]:");

    // 4. Scenario 5: caption-only beat without audioFile or durationSec -> exit 1 with MISSING_BEAT_DURATION
    const capOnlySb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b-cap",
              caption: "No timing specified.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "cap-only.json"), JSON.stringify(capOnlySb), "utf8");
    const capOnlyRes = await captureCli(
      ["video", "check", "slides/deck.json", "story/cap-only.json", "-f", "json"],
      { cwd: root },
    );
    expect(capOnlyRes.exitCode).toBe(1);
    expect(capOnlyRes.stderr).toBe("");
    const capOnlyJson = parseJsonOutput(capOnlyRes.stdout);
    expect(capOnlyJson.hasErrors).toBe(true);
    expect(capOnlyJson.video.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(
      true,
    );
  });

  it("exits 1 and surfaces spatial Pass 3 errors, temporal errors, and odd storyboard.video width in one pass", async () => {
    const dir = makeTempDir("f10-cli-vid-fail1-");
    writeFileSync(
      join(dir, "overflow.json"),
      JSON.stringify(makeCleanSlides({ overflow: true })),
      "utf8",
    );

    // Combined spatial OVERFLOW + temporal UNKNOWN_TARGET
    const sbErrors = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Quarterly update.",
              durationSec: 1.5,
              actions: [{ effect: "reveal", target: target.node("missingNode") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "sb-errors.json"), JSON.stringify(sbErrors), "utf8");

    const textFail = await captureCli(["video", "check", "overflow.json", "sb-errors.json"], {
      cwd: dir,
    });
    expect(textFail.exitCode).toBe(1);
    expect(textFail.stderr).toBe("");
    expect(textFail.stdout).toMatch(/^Spatial Diagnostics \(\d+\):\n/);
    expect(textFail.stdout).toContain("`OVERFLOW`");
    expect(textFail.stdout).toContain("\n\nVideo Audit [FAIL]");
    expect(textFail.stdout).toContain("[UNKNOWN_TARGET]");

    // Odd storyboard.video width 1921 flows into validateVideoConfig and exits 1 (not usage exit 2!)
    writeFileSync(join(dir, "clean.json"), JSON.stringify(makeCleanSlides()), "utf8");
    const sbOdd = storyboard({
      video: { widthPx: 1921, heightPx: 1080, fps: 30 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Valid caption.",
              durationSec: 1.5,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "sb-odd.json"), JSON.stringify(sbOdd), "utf8");

    const oddWidth = await captureCli(
      ["video", "check", "clean.json", "sb-odd.json", "-f", "json"],
      { cwd: dir },
    );
    expect(oddWidth.exitCode).toBe(1);
    const oddJson = parseJsonOutput(oddWidth.stdout);
    expect(oddJson.hasErrors).toBe(true);
    expect(oddJson.video.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG")).toBe(true);

    // Exit 2 on Pass 1-2 F10Error, malformed storyboard JSON, bad module extension, and VideoError thrown from TS module
    const sbClean = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Valid caption.",
              durationSec: 1.5,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "sb-clean.json"), JSON.stringify(sbClean), "utf8");
    writeFileSync(join(dir, "bad-doc.json"), JSON.stringify({ pages: [] }), "utf8");
    const pass1Fail = await captureCli(["video", "check", "bad-doc.json", "sb-clean.json"], {
      cwd: dir,
    });
    expect(pass1Fail.exitCode).toBe(2);
    expect(pass1Fail.stderr).toMatch(/^error\[[A-Z_]+\]/);

    writeFileSync(join(dir, "bad-sb.json"), JSON.stringify({ scenes: "nope" }), "utf8");
    const badSb = await captureCli(["video", "check", "clean.json", "bad-sb.json"], {
      cwd: dir,
    });
    expect(badSb.exitCode).toBe(2);
    expect(badSb.stderr).toContain("error[INVALID_VALUE]");

    const badExt = await captureCli(["video", "check", "clean.json", "story.yaml"], {
      cwd: dir,
    });
    expect(badExt.exitCode).toBe(2);
    expect(badExt.stderr).toContain("unsupported input file extension");

    const throwingTs = join(dir, "throw-video-err.ts");
    writeFileSync(
      throwingTs,
      `export default () => { const e = new Error("custom video failure"); e.name = "VideoError"; Object.assign(e, { code: "AUDIO_FILE_NOT_FOUND" }); throw e; };\n`,
      "utf8",
    );
    const modVideoErr = await captureCli(["video", "check", "clean.json", "throw-video-err.ts"], {
      cwd: dir,
    });
    expect(modVideoErr.exitCode).toBe(2);
    expect(modVideoErr.stderr).toBe("error[AUDIO_FILE_NOT_FOUND]: custom video failure\n");
  });

  it("runs built dist/node/bin.js cleanly with PATH='' (100% FFmpeg-free, including local WAV beat audio)", async () => {
    const dir = makeTempDir("f10-cli-vid-bin-");
    writeFileSync(join(dir, "slides.json"), JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(join(dir, "clip.wav"), makeToneWav(24_000, 1.0));
    writeFileSync(
      join(dir, "story.json"),
      JSON.stringify(
        storyboard({
          scenes: [
            scene({
              pageId: "slide1",
              beats: [
                beat({
                  id: "b0",
                  caption: "Zero ffmpeg required.",
                  audioFile: "clip.wav",
                  actions: [{ effect: "reveal", target: target.node("hero") }],
                }),
                beat({
                  id: "b1",
                  durationSec: 1.5,
                }),
              ],
            }),
          ],
        }),
      ),
      "utf8",
    );

    const proc = await new Promise<CaptureResult>((resolveRun, rejectRun) => {
      const child = spawn(
        process.execPath,
        [DIST_BIN_PATH, "video", "check", "slides.json", "story.json", "-f", "json"],
        {
          cwd: dir,
          env: { PATH: "" },
          stdio: ["ignore", "pipe", "pipe"],
        },
      );
      let stdout = "";
      let stderr = "";
      child.stdout.setEncoding("utf8");
      child.stderr.setEncoding("utf8");
      child.stdout.on("data", (c: string) => {
        stdout += c;
      });
      child.stderr.on("data", (c: string) => {
        stderr += c;
      });
      child.once("error", rejectRun);
      child.once("close", (code) => {
        resolveRun({ exitCode: code ?? -1, stdout, stderr });
      });
    });

    expect(proc.exitCode).toBe(0);
    expect(proc.stderr).toBe("");
    const parsed = parseJsonOutput(proc.stdout);
    expect(parsed.hasErrors).toBe(false);
    expect(parsed.audio).toEqual({ totalBeats: 2, audioBeats: 1, silentBeats: 1 });
  });
});

describe("f10 video render CLI (trimmed grammar, unified --font, TTY-aware stderr throttling, env vars, and exit codes 0/1/2)", () => {
  it("routes video render help topics, verifies trimmed help, parses surviving options, and rejects invalid and every removed flag including --estimate/--offline with exit 2 (Scenario 8)", async () => {
    const dir = makeTempDir("f10-cli-vrender-help-");

    const renderHelp = formatHelp("video-render");
    for (const surviving of [
      "-o, --output <path>",
      "--draft",
      "--srt <path>",
      "--vtt <path>",
      "--font <path>",
      "-h, --help",
      "F10_FFMPEG_PATH",
    ]) {
      expect(renderHelp, `video-render help missing ${surviving}`).toContain(surviving);
    }
    for (const removed of [
      "--estimate",
      "--offline",
      "F10_TTS_CACHE_DIR",
      "--preset",
      "--width",
      "--height",
      "--fps",
      "--cache-dir",
      "--concurrency",
      "--warn-unreferenced-targets",
      "--music",
      "--no-music",
      "--music-volume",
      "--music-duck",
      "--music-fade-in",
      "--music-fade-out",
      "--music-offset",
      "--no-music-loop",
      "--workers",
      "--max-in-flight",
      "--ffmpeg",
      "--quiet",
      "--format",
      "--font-dir",
      "--no-bundled-fonts",
      "--base-dir",
      "--wrappers",
    ]) {
      expect(renderHelp, `video-render help must omit ${removed}`).not.toContain(removed);
    }

    for (const args of [
      ["video", "render", "--help"],
      ["video", "render", "-h"],
      ["video", "--help", "render"],
    ]) {
      const res = await captureCli(args, { cwd: dir });
      expect(res.exitCode).toBe(0);
      expect(res.stdout).toBe(formatHelp("video-render"));
      expect(res.stderr).toBe("");
    }

    const parsedRender = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--draft",
      "--srt",
      "out.srt",
      "--vtt",
      "out.vtt",
      "--font",
      "a.ttf",
      "--font",
      "fonts",
    ]);
    expect(parsedRender).toEqual({
      kind: "video-render",
      slides: "slides.json",
      storyboard: "sb.json",
      output: "out.mp4",
      quality: "draft",
      srt: "out.srt",
      vtt: "out.vtt",
      fontPaths: ["a.ttf", "fonts"],
    });

    // Distinct parent-relative paths must NOT falsely collide during CLI parsing
    const distinctParentPaths = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "../out.mp4",
      "--srt",
      "../../out.mp4",
      "--vtt",
      "../../../out.mp4",
    ]);
    expect(distinctParentPaths).toMatchObject({
      kind: "video-render",
      output: "../out.mp4",
      srt: "../../out.mp4",
      vtt: "../../../out.mp4",
    });

    // Usage errors & EVERY removed video-render flag -> CliUsageError & exit 2
    for (const badArgs of [
      ["video", "render"],
      ["video", "render", "slides.json", "sb.json"],
      ["video", "render", "slides.json", "sb.json", "-o", "-"],
      ["video", "render", "slides.json", "sb.json", "-o", "   "],
      ["video", "render", "-", "-", "-o", "out.mp4"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--srt", "-"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--vtt", "-"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--srt", "./out.mp4"],
      ["video", "render", "slides.json", "sb.json", "-o", "a/../out.mp4", "--srt", "out.mp4"],
      ["video", "render", "slides.json", "sb.json", "-o", "/a/b/../c", "--srt", "/a/c"],
      ["video", "render", "slides.json", "sb.json", "-o", "../a/../out.mp4", "--srt", "../out.mp4"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--vtt", "out.mp4"],
      [
        "video",
        "render",
        "slides.json",
        "sb.json",
        "-o",
        "out.mp4",
        "--srt",
        "sub.txt",
        "--vtt",
        "./sub.txt",
      ],
      // Removed flags
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--estimate"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--offline"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--preset", "1080p"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--width", "1920"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--height", "1080"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--fps", "30"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--cache-dir", "cache"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--concurrency", "2"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--warn-unreferenced-targets"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music", "bed.wav"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--no-music"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music-volume", "-12"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music-duck", "-8"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music-fade-in", "0.5"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music-fade-out", "1"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--music-offset", "0.5"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--no-music-loop"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--workers", "2"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--max-in-flight", "4"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--ffmpeg", "ffmpeg"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "-q"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--quiet"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "-f", "json"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--format", "text"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--font-dir", "fonts"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--no-bundled-fonts"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--base-dir", "."],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--wrappers"],
    ]) {
      expect(() => parseCliArgs(badArgs), badArgs.join(" ")).toThrowError(CliUsageError);
      const res = await captureCli(badArgs, { cwd: dir });
      expect(res.exitCode, badArgs.join(" ")).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }

    // Real-cwd mixed absolute/relative path collisions pass syntax parsing but fail cleanly at runtime (exit 2)
    const nestedCwd = join(dir, "nested");
    mkdirSync(nestedCwd, { recursive: true });
    for (const mixedCollisionArgs of [
      [
        "video",
        "render",
        "slides.json",
        "sb.json",
        "-o",
        "out.mp4",
        "--srt",
        join(nestedCwd, "out.mp4"),
      ],
      [
        "video",
        "render",
        "slides.json",
        "sb.json",
        "-o",
        "../out.mp4",
        "--vtt",
        join(dir, "out.mp4"),
      ],
      [
        "video",
        "render",
        "slides.json",
        "sb.json",
        "-o",
        "video.mp4",
        "--srt",
        "sub.txt",
        "--vtt",
        join(nestedCwd, "sub.txt"),
      ],
    ]) {
      expect(() => parseCliArgs(mixedCollisionArgs), mixedCollisionArgs.join(" ")).not.toThrow();
      const res = await captureCli(mixedCollisionArgs, { cwd: nestedCwd });
      expect(res.exitCode, mixedCollisionArgs.join(" ")).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toContain("must not point to the same path");
    }
  });

  it("renders plain multi-line text stdout, throttles stderr raster progress (200ms TTY vs 2000ms non-TTY and omitted stderrIsTty), writes sidecars, and honors separate baseDirs (Scenario 7)", async () => {
    const root = makeTempDir("f10-cli-vrender-e2e-");
    const slidesDir = join(root, "slides");
    const storyDir = join(root, "story");
    mkdirSync(slidesDir, { recursive: true });
    mkdirSync(storyDir, { recursive: true });

    // Slides BuiltDocument with assetFile rooted in slidesDir
    writeFileSync(join(slidesDir, "icon.png"), VALID_PNG_1X1);
    const slidesBuilt = builtDocument({
      spec: document({
        defaultTheme: "base",
        defaultPageSize: { width: 480, height: 270 },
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
            size: { width: 480, height: 270 },
            root: box({
              id: "hero",
              width: 240,
              height: 80,
              child: image("icon", { width: 40, height: 40 }),
            }),
          }),
        ],
      }),
      assets: { icon: assetFile("icon.png") },
    });
    writeFileSync(join(slidesDir, "deck.json"), JSON.stringify(slidesBuilt), "utf8");

    // Pre-recorded WAV rooted in storyDir + 0.8s reveal -> ~13 unique render units at 15fps
    writeFileSync(join(storyDir, "clip.wav"), makeToneWav(24_000, 1.0));
    const sb = storyboard({
      video: { widthPx: 320, heightPx: 180, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Separate directory narration.",
              audioFile: "clip.wav",
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.8 }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "story.json"), JSON.stringify(sb), "utf8");

    // Control performance.now() in 300ms steps so 200ms TTY logs every unit while 2000ms non-TTY throttles intermediate units
    let clockMs = 0;
    vi.spyOn(performance, "now").mockImplementation(() => {
      clockMs += 300;
      return clockMs;
    });

    // 1. TTY stderr (200ms throttle) + --srt + --vtt
    const ttyRes = await captureCli(
      [
        "video",
        "render",
        "slides/deck.json",
        "story/story.json",
        "-o",
        "out/video-tty.mp4",
        "--srt",
        "out/video.srt",
        "--vtt",
        "out/video.vtt",
        "--draft",
      ],
      { cwd: root, stderrIsTty: true },
    );
    expect(ttyRes.exitCode, ttyRes.stderr).toBe(0);
    // Stdout is strictly plain multi-line text status summary
    expect(ttyRes.stdout).toContain(`Rendered ${join(root, "out/video-tty.mp4")}`);
    expect(ttyRes.stdout).toContain("320x180 @ 15fps, draft");
    expect(ttyRes.stdout).toContain("Timeline:");
    expect(ttyRes.stdout).toMatch(
      /Audio: normalization=(linear|dynamic) \| warnings=0 \| elapsed=\d+ms/,
    );
    expect(ttyRes.stdout).not.toContain("source=");
    expect(ttyRes.stdout).toContain(`SRT: ${join(root, "out/video.srt")} (1 cues)`);
    expect(ttyRes.stdout).toContain(`VTT: ${join(root, "out/video.vtt")} (1 cues)`);
    expect(() => {
      JSON.parse(ttyRes.stdout);
    }).toThrow();

    expect(ttyRes.stderr).toContain("Mastered narration audio");
    expect(ttyRes.stderr).toContain("Finalizing MP4...");
    const ttyRasterLines = ttyRes.stderr
      .split("\n")
      .filter((line) => line.startsWith("Rendering frames:"));
    expect(ttyRasterLines.length).toBeGreaterThanOrEqual(10);
    expect(ttyRasterLines[0]).toContain("(1/");

    assertFaststartMoovBeforeMdat(join(root, "out/video-tty.mp4"));
    const probe = await probeMp4(join(root, "out/video-tty.mp4"));
    expect(probe.video.width).toBe(320);
    expect(probe.video.height).toBe(180);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(readFileSync(join(root, "out/video.srt"), "utf8")).toContain(
      "Separate directory narration.",
    );
    expect(readFileSync(join(root, "out/video.vtt"), "utf8")).toContain("WEBVTT");

    // 2. Non-TTY stderr (2000ms throttle) logs first & last unit + strictly fewer intermediate units
    clockMs = 0;
    const nonTtyRes = await captureCli(
      [
        "video",
        "render",
        "slides/deck.json",
        "story/story.json",
        "-o",
        "out/video-nontty.mp4",
        "--draft",
      ],
      { cwd: root, stderrIsTty: false },
    );
    expect(nonTtyRes.exitCode, nonTtyRes.stderr).toBe(0);
    expect(nonTtyRes.stdout).toContain("320x180 @ 15fps, draft");
    expect(nonTtyRes.stderr).toContain("Mastered narration audio");
    expect(nonTtyRes.stderr).toContain("Finalizing MP4...");
    const nonTtyRasterLines = nonTtyRes.stderr
      .split("\n")
      .filter((line) => line.startsWith("Rendering frames:"));
    expect(nonTtyRasterLines.length).toBeGreaterThanOrEqual(2);
    expect(nonTtyRasterLines.length).toBeLessThan(ttyRasterLines.length);
    expect(nonTtyRasterLines[0]).toContain("(1/");
    expect(nonTtyRasterLines.at(-1)).toBe(ttyRasterLines.at(-1));

    // 3. Omitted stderrIsTty defaults to non-TTY 2000ms even if ambient process.stderr.isTTY is true
    const originalStderrIsTty = Object.getOwnPropertyDescriptor(process.stderr, "isTTY");
    Object.defineProperty(process.stderr, "isTTY", {
      value: true,
      configurable: true,
      writable: true,
    });
    try {
      clockMs = 0;
      const omittedRes = await captureCli(
        [
          "video",
          "render",
          "slides/deck.json",
          "story/story.json",
          "-o",
          "out/video-omitted.mp4",
          "--draft",
        ],
        { cwd: root },
      );
      expect(omittedRes.exitCode, omittedRes.stderr).toBe(0);
      const omittedRasterLines = omittedRes.stderr
        .split("\n")
        .filter((line) => line.startsWith("Rendering frames:"));
      expect(omittedRasterLines).toEqual(nonTtyRasterLines);
    } finally {
      if (originalStderrIsTty !== undefined) {
        Object.defineProperty(process.stderr, "isTTY", originalStderrIsTty);
      } else {
        Reflect.deleteProperty(process.stderr, "isTTY");
      }
    }
  }, 30_000);

  it("supports unified --font <path> (file, dir, repeated/interleaved) composed additively after BuiltDocument.fonts + bundledLatin: false on video check & video render, and rejects bad --font with INVALID_FONT (Scenario 5)", async () => {
    const root = makeTempDir("f10-cli-vid-fonts-");
    const slidesDir = join(root, "slides");
    const docFontsDir = join(slidesDir, "fonts");
    const cliFileDir = join(root, "cli-file");
    const cliFontDir = join(root, "cli-dir");
    const emptyDir = join(root, "empty-fonts");
    const storyDir = join(root, "story");
    mkdirSync(docFontsDir, { recursive: true });
    mkdirSync(cliFileDir, { recursive: true });
    mkdirSync(cliFontDir, { recursive: true });
    mkdirSync(emptyDir, { recursive: true });
    mkdirSync(storyDir, { recursive: true });

    // Three custom fonts covering distinct characters: BuiltDocument.fonts dir + CLI file + CLI dir
    writeFileSync(
      join(docFontsDir, "a.ttf"),
      buildSyntheticCjkFont({ family: "DocFontA", postscript: "DocFontA-Regular", chars: "中文" }),
    );
    writeFileSync(
      join(cliFileDir, "b.ttf"),
      buildSyntheticCjkFont({ family: "CliFileB", postscript: "CliFileB-Regular", chars: "收入" }),
    );
    writeFileSync(
      join(cliFontDir, "c.ttf"),
      buildSyntheticCjkFont({ family: "CliDirC", postscript: "CliDirC-Regular", chars: "目标" }),
    );
    writeFileSync(join(slidesDir, "icon.png"), VALID_PNG_1X1);

    const slidesBuilt = builtDocument({
      spec: document({
        defaultTheme: "custom",
        defaultPageSize: { width: 480, height: 270 },
        themes: {
          custom: theme({
            colors: { bg: "#FFFFFF", ink: "#111827" },
            fonts: {
              sans: ["DocFontA", "CliFileB", "CliDirC"],
            },
            textStyles: {
              body: { fontRole: "sans", size: 16, weight: 400, leading: 20, color: "ink" },
            },
            tableStyles: {},
          }),
        },
        pages: [
          page(
            { id: "slide1", size: { width: 480, height: 270 } },
            box(
              { id: "hero", padding: 16 },
              stack({ gap: 8 }, [
                text("body", "中文收入目标"),
                image("icon", { width: 24, height: 24 }),
              ]),
            ),
          ),
        ],
      }),
      assets: { icon: assetFile("icon.png") },
      fonts: [fontDir("fonts")],
      bundledLatin: false,
    });
    writeFileSync(join(slidesDir, "deck.json"), JSON.stringify(slidesBuilt), "utf8");

    const sb = storyboard({
      video: { widthPx: 320, heightPx: 180, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Custom font composition.",
              durationSec: 1.2,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.2 }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "sb.json"), JSON.stringify(sb), "utf8");

    // 1. Without CLI --font: DocFontA (index 0 from BuiltDocument.fonts) resolves, while CliFileB (index 1) fails Pass 2 UNKNOWN_FONT_FAMILY
    const missingCliFile = await captureCli(
      ["video", "check", "slides/deck.json", "story/sb.json", "-f", "json"],
      { cwd: root },
    );
    expect(missingCliFile.exitCode).toBe(2);
    expect(missingCliFile.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");
    expect(missingCliFile.stderr).toContain("CliFileB");

    // 1b. With only --font cli-file/b.ttf: DocFontA & CliFileB resolve, while CliDirC (index 2) fails Pass 2 UNKNOWN_FONT_FAMILY
    const missingCliDir = await captureCli(
      [
        "video",
        "check",
        "slides/deck.json",
        "story/sb.json",
        "--font",
        "cli-file/b.ttf",
        "-f",
        "json",
      ],
      { cwd: root },
    );
    expect(missingCliDir.exitCode).toBe(2);
    expect(missingCliDir.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");
    expect(missingCliDir.stderr).toContain("CliDirC");

    // 2. With repeated interleaved CLI --font <file> and --font <dir>: 0 MISSING_GLYPH in check & clean render!
    const okCheck = await captureCli(
      [
        "video",
        "check",
        "slides/deck.json",
        "story/sb.json",
        "--font",
        "cli-file/b.ttf",
        "--font",
        "cli-dir",
        "-f",
        "json",
      ],
      { cwd: root },
    );
    expect(okCheck.exitCode, okCheck.stderr).toBe(0);
    const okCheckJson = parseJsonOutput(okCheck.stdout);
    expect(okCheckJson.hasErrors).toBe(false);
    expect(okCheckJson.spatial.diagnostics.filter((d) => d.code === "MISSING_GLYPH")).toHaveLength(
      0,
    );

    // 3. video render unwraps BuiltDocument (stripping fonts/bundledLatin) and renders MP4 cleanly
    const okRender = await captureCli(
      [
        "video",
        "render",
        "slides/deck.json",
        "story/sb.json",
        "--draft",
        "--font",
        "cli-file/b.ttf",
        "--font",
        "cli-dir",
        "-o",
        "out/custom-fonts.mp4",
      ],
      { cwd: root },
    );
    expect(okRender.exitCode, okRender.stderr).toBe(0);
    expect(okRender.stdout).toContain("320x180 @ 15fps, draft");
    expect(okRender.stdout).toContain("warnings=0");
    const probe = await probeMp4(join(root, "out/custom-fonts.mp4"));
    expect(probe.video.width).toBe(320);
    expect(probe.video.height).toBe(180);

    // 4. BuiltDocument.bundledLatin: false is respected (Instrument Sans fails Pass 2 UNKNOWN_FONT_FAMILY)
    const noBundledDoc = builtDocument({
      spec: makeCleanSlides(),
      bundledLatin: false,
    });
    writeFileSync(join(slidesDir, "no-bundled.json"), JSON.stringify(noBundledDoc), "utf8");
    const noBundledCheck = await captureCli(
      ["video", "check", "slides/no-bundled.json", "story/sb.json", "-f", "json"],
      { cwd: root },
    );
    expect(noBundledCheck.exitCode).toBe(2);
    expect(noBundledCheck.stderr).toContain("error[UNKNOWN_FONT_FAMILY]");

    // 5. Invalid --font inputs exit 2 with error[INVALID_FONT]: on both video check and video render
    const brokenSymlink = join(root, "broken.ttf");
    symlinkSync(join(root, "does-not-exist.ttf"), brokenSymlink);
    const corruptFont = join(root, "corrupt.ttf");
    writeFileSync(corruptFont, new Uint8Array([0x00, 0x01, 0x02, 0x03]));

    for (const badFont of ["   ", "missing.ttf", "empty-fonts", "broken.ttf", "corrupt.ttf"]) {
      const badCheck = await captureCli(
        ["video", "check", "slides/deck.json", "story/sb.json", "--font", badFont],
        { cwd: root },
      );
      expect(badCheck.exitCode, `check --font ${badFont}`).toBe(2);
      expect(badCheck.stdout).toBe("");
      expect(badCheck.stderr, `check --font ${badFont}`).toMatch(/^error\[INVALID_FONT\]:/);

      const badRender = await captureCli(
        [
          "video",
          "render",
          "slides/deck.json",
          "story/sb.json",
          "--font",
          badFont,
          "-o",
          "out/never.mp4",
        ],
        { cwd: root },
      );
      expect(badRender.exitCode, `render --font ${badFont}`).toBe(2);
      expect(badRender.stdout).toBe("");
      expect(badRender.stderr, `render --font ${badFont}`).toMatch(/^error\[INVALID_FONT\]:/);
    }
  }, 30_000);

  it("exits 1 on blocked spatial/invalid storyboard.video errors (even under --draft) and exits 2 on F10_FFMPEG_PATH, missing beat WAV, and Pass 1 errors", async () => {
    const dir = makeTempDir("f10-cli-vrender-codes-");
    writeFileSync(join(dir, "clean.json"), JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(
      join(dir, "overflow.json"),
      JSON.stringify(makeCleanSlides({ overflow: true })),
      "utf8",
    );
    const cleanSb = storyboard({
      video: { widthPx: 160, heightPx: 90, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Clean beat.",
              durationSec: 0.4,
              pauseAfter: 0.1,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "clean-sb.json"), JSON.stringify(cleanSb), "utf8");

    const oddSb = storyboard({
      video: { widthPx: 1921, heightPx: 1080, fps: 30 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Odd width.",
              durationSec: 0.4,
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "odd-sb.json"), JSON.stringify(oddSb), "utf8");

    // Exit 1: spatial OVERFLOW -> empty stdout, error[VIDEO_RENDER_BLOCKED] + spatial diagnostics on stderr
    const blockedText = await captureCli(
      ["video", "render", "overflow.json", "clean-sb.json", "-o", "never/out.mp4"],
      { cwd: dir },
    );
    expect(blockedText.exitCode).toBe(1);
    expect(blockedText.stdout).toBe("");
    expect(blockedText.stderr).toContain("error[VIDEO_RENDER_BLOCKED]:");
    expect(blockedText.stderr).toContain("`OVERFLOW`");
    expect(existsSync(join(dir, "never"))).toBe(false);

    // Exit 1: odd storyboard.video width under --draft must NOT silently round into valid draft dims
    const blockedOdd = await captureCli(
      ["video", "render", "clean.json", "odd-sb.json", "-o", "never-odd/out.mp4", "--draft"],
      { cwd: dir },
    );
    expect(blockedOdd.exitCode).toBe(1);
    expect(blockedOdd.stdout).toBe("");
    expect(blockedOdd.stderr).toContain("error[VIDEO_RENDER_BLOCKED]:");
    expect(blockedOdd.stderr).toContain("[INVALID_VIDEO_CONFIG]");
    expect(existsSync(join(dir, "never-odd"))).toBe(false);

    // Exit 2: F10_FFMPEG_PATH pointing to a relative missing binary
    const envMissingFfmpeg = await captureCli(
      ["video", "render", "clean.json", "clean-sb.json", "-o", "out.mp4", "--draft"],
      { cwd: dir, env: { F10_FFMPEG_PATH: "./missing-ffmpeg-bin" } },
    );
    expect(envMissingFfmpeg.exitCode).toBe(2);
    expect(envMissingFfmpeg.stdout).toBe("");
    expect(envMissingFfmpeg.stderr).toContain("error[FFMPEG_NOT_FOUND]:");

    // Exit 2: F10_FFMPEG_PATH pointing to a relative failing executable script (exiting 42)
    const fakeBin = join(dir, "fake-ffmpeg.sh");
    writeFileSync(fakeBin, `#!/bin/sh\necho "cli fake fail" >&2\nexit 42\n`, "utf8");
    chmodSync(fakeBin, 0o755);
    const envFailFfmpeg = await captureCli(
      ["video", "render", "clean.json", "clean-sb.json", "-o", "out2.mp4", "--draft"],
      { cwd: dir, env: { F10_FFMPEG_PATH: "./fake-ffmpeg.sh" } },
    );
    expect(envFailFfmpeg.exitCode).toBe(2);
    expect(envFailFfmpeg.stdout).toBe("");
    expect(envFailFfmpeg.stderr).toContain("error[FFMPEG_FAILED]:");
    expect(envFailFfmpeg.stderr).toContain("cli fake fail");

    // Exit 2: Missing local beat WAV -> AUDIO_FILE_NOT_FOUND
    const missingWavSb = storyboard({
      video: { widthPx: 160, heightPx: 90, fps: 15 },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b-missing",
              audioFile: "missing.wav",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "missing-wav-sb.json"), JSON.stringify(missingWavSb), "utf8");
    const missingWavRender = await captureCli(
      ["video", "render", "clean.json", "missing-wav-sb.json", "-o", "out-missing.mp4", "--draft"],
      { cwd: dir },
    );
    expect(missingWavRender.exitCode).toBe(2);
    expect(missingWavRender.stdout).toBe("");
    expect(missingWavRender.stderr).toContain("error[AUDIO_FILE_NOT_FOUND]:");

    // Exit 2: Pass 1 schema error
    writeFileSync(join(dir, "bad.json"), JSON.stringify({ pages: [] }), "utf8");
    const pass1Fail = await captureCli(
      ["video", "render", "bad.json", "clean-sb.json", "-o", "out4.mp4"],
      { cwd: dir },
    );
    expect(pass1Fail.exitCode).toBe(2);
    expect(pass1Fail.stdout).toBe("");
    expect(pass1Fail.stderr).toMatch(/^error\[[A-Z_]+\]/);

    // Exit 2 with error[INVALID_JSON]: nested double-envelope BuiltDocuments must never double-unwrap on video check or video render
    const validSlides = makeCleanSlides();
    const doubleNestedCases = [
      { name: "nested-spec.json", payload: { spec: { spec: validSlides } } },
      { name: "extra-spec.json", payload: { spec: { ...validSlides, spec: validSlides } } },
    ] as const;
    for (const c of doubleNestedCases) {
      writeFileSync(join(dir, c.name), JSON.stringify(c.payload), "utf8");
      const vCheck = await captureCli(["video", "check", c.name, "clean-sb.json"], {
        cwd: dir,
      });
      expect(vCheck.exitCode, `video check ${c.name}`).toBe(2);
      expect(vCheck.stdout).toBe("");
      expect(vCheck.stderr, `video check ${c.name}`).toContain("error[INVALID_JSON]");

      const vRender = await captureCli(
        ["video", "render", c.name, "clean-sb.json", "-o", "never-nested.mp4"],
        { cwd: dir },
      );
      expect(vRender.exitCode, `video render ${c.name}`).toBe(2);
      expect(vRender.stdout).toBe("");
      expect(vRender.stderr, `video render ${c.name}`).toContain("error[INVALID_JSON]");
    }
  }, 30_000);

  it("executes end-to-end f10 video render via built dist/node/bin.js subprocess", async () => {
    const dir = makeTempDir("f10-cli-vrender-bin-");
    writeFileSync(join(dir, "slides.json"), JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(
      join(dir, "story.json"),
      JSON.stringify(
        storyboard({
          video: { widthPx: 320, heightPx: 180, fps: 15 },
          scenes: [
            scene({
              pageId: "slide1",
              beats: [
                beat({
                  id: "b0",
                  caption: "Subprocess render verified.",
                  durationSec: 1.2,
                  pauseAfter: 0.2,
                  actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.2 }],
                }),
              ],
            }),
          ],
        }),
      ),
      "utf8",
    );

    const proc = await new Promise<CaptureResult>((resolveRun, rejectRun) => {
      const child = spawn(
        process.execPath,
        [
          DIST_BIN_PATH,
          "video",
          "render",
          "slides.json",
          "story.json",
          "-o",
          "rendered.mp4",
          "--srt",
          "rendered.srt",
          "--draft",
        ],
        {
          cwd: dir,
          stdio: ["ignore", "pipe", "pipe"],
        },
      );
      let stdout = "";
      let stderr = "";
      child.stdout.setEncoding("utf8");
      child.stderr.setEncoding("utf8");
      child.stdout.on("data", (c: string) => {
        stdout += c;
      });
      child.stderr.on("data", (c: string) => {
        stderr += c;
      });
      child.once("error", rejectRun);
      child.once("close", (code) => {
        resolveRun({ exitCode: code ?? -1, stdout, stderr });
      });
    });

    expect(proc.exitCode, proc.stderr).toBe(0);
    expect(proc.stderr).toContain("Rendering frames:");
    expect(proc.stderr).toContain("Finalizing MP4...");
    expect(proc.stdout).toContain(`Rendered ${join(dir, "rendered.mp4")}`);
    expect(proc.stdout).toContain("320x180 @ 15fps, draft");
    expect(proc.stdout).toContain("warnings=0");
    expect(proc.stdout).toContain(`SRT: ${join(dir, "rendered.srt")} (1 cues)`);
    assertFaststartMoovBeforeMdat(join(dir, "rendered.mp4"));
    const probe = await probeMp4(join(dir, "rendered.mp4"));
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(320);
    expect(probe.video.height).toBe(180);
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorRange).toBe("tv");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    // Unused named nodes produce 0 warnings by default on video render
    writeFileSync(
      join(dir, "slides-unused.json"),
      JSON.stringify(makeCleanSlides({ extraUnusedId: true })),
      "utf8",
    );
    const defaultRenderRes = await captureCli(
      [
        "video",
        "render",
        "slides-unused.json",
        "story.json",
        "-o",
        "unused-default.mp4",
        "--draft",
      ],
      { cwd: dir },
    );
    expect(defaultRenderRes.exitCode, defaultRenderRes.stderr).toBe(0);
    expect(defaultRenderRes.stdout).toContain("warnings=0");
  }, 30_000);

  it("executes multi-scene .ts fixture via dist/node/bin.js (video check + video render --draft --srt --vtt) with mixed local beat WAV, target.*, all surviving actions, transitions, +faststart, and BT.709/CFR/AAC parity", async () => {
    const dir = makeTempDir("f10-cli-multi-scene-e2e-");
    const nodeModulesDir = join(dir, "node_modules");
    mkdirSync(nodeModulesDir, { recursive: true });
    symlinkSync(REPO_ROOT, join(nodeModulesDir, "f10-engine"), "dir");

    const slidesTs = `
import {
  box,
  bus,
  busBranch,
  chart,
  diagram,
  discMarker,
  document,
  edge,
  flex,
  fr,
  growthArrow,
  hRule,
  list,
  listItem,
  page,
  port,
  row,
  stack,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
} from "f10-engine";

const briefingTheme = theme({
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
    body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" },
    small: { fontRole: "sans", size: 10, weight: 500, leading: 13, color: "muted" },
    caption: { fontRole: "sans", size: 12, weight: 500, leading: 16, color: "bg" },
  },
  tableStyles: {
    clean: {
      headerTextStyle: "small",
      textStyle: "body",
      headerFill: "surface",
      cellPadding: 8,
    },
  },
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
      regular: { tickSize: 9, axisLabelSize: 10, valueSize: 9, legendSize: 9 },
      compact: { tickSize: 7.5, axisLabelSize: 8, valueSize: 7.5, legendSize: 8 },
    },
  },
});

export default document({
  defaultTheme: "briefing",
  defaultPageSize: { width: 960, height: 540 },
  themes: { briefing: briefingTheme },
  pages: [
    page(
      { id: "revenue", fill: "bg" },
      box(
        { padding: 32 },
        stack({ gap: 14 }, [
          text("title", "FY26E ARR Trajectory", { id: "rev-title" }),
          hRule({ id: "rev-rule", color: "border", weight: 1.5 }),
          flex(
            1,
            box(
              { padding: 12, fill: "surface", radius: 6 },
              chart(
                timelineBars({
                  categories: ["FY24", "FY25", "FY26E"],
                  values: [220, 328, 420],
                  marks: [
                    growthArrow({
                      startIndex: 1,
                      startValue: 328,
                      endIndex: 2,
                      endValue: 420,
                      label: "+28% YoY",
                    }),
                  ],
                }),
                { id: "rev-chart" },
              ),
            ),
          ),
        ]),
      ),
    ),
    page(
      { id: "ops", fill: "bg" },
      box(
        { padding: 32 },
        stack({ gap: 14 }, [
          text("title", "Unit Economics & Delivery Flow", { id: "ops-title" }),
          flex(
            1,
            row({ gap: 24 }, [
              flex(
                1,
                stack({ gap: 14 }, [
                  table({
                    id: "ops-table",
                    tableStyle: "clean",
                    columns: [tableColumn(fr(2)), tableColumn(fr(1), { align: "end" })],
                    headers: [tableHeaderRow(["Metric", "FY26E"])],
                    rows: [
                      tableRow([tableCell("Revenue"), tableCell("$420M")]),
                      tableRow([tableCell("NRR"), tableCell("118%")]),
                      tableRow([tableCell("EBITDA"), tableCell("$112M")], { kind: "total" }),
                    ],
                  }),
                  list(
                    {
                      id: "ops-list",
                      textStyle: "body",
                      marker: discMarker(4),
                      indent: 14,
                      subIndent: 14,
                      itemGap: 6,
                    },
                    [
                      listItem("Enterprise net retention reached 118%"),
                      listItem("Single compiler powers PDF, PPTX, and MP4"),
                    ],
                  ),
                ]),
              ),
              flex(
                1,
                diagram(
                  {
                    id: "ops-diag",
                    connectors: [
                      edge({
                        from: port("src", "bottom"),
                        to: port("hub", "top"),
                        stroke: { weight: 1.5, color: "accent" },
                        endArrow: "triangle",
                      }),
                      bus({
                        from: port("hub", "bottom"),
                        stroke: { weight: 1.5, color: "accent2" },
                        endArrow: "triangle",
                        branches: [busBranch(port("pdf", "top")), busBranch(port("mp4", "top"))],
                      }),
                    ],
                  },
                  box(
                    { padding: 20, fill: "surface", radius: 6 },
                    stack({ gap: 40, align: "center" }, [
                      box(
                        {
                          anchor: "src",
                          padding: [8, 16],
                          fill: "bg",
                          stroke: { weight: 1, color: "border" },
                          radius: 4,
                        },
                        text("body", "TypeScript Deck"),
                      ),
                      box(
                        {
                          anchor: "hub",
                          padding: [8, 16],
                          fill: "bg",
                          stroke: { weight: 1, color: "border" },
                          radius: 4,
                        },
                        text("body", "f10 Core"),
                      ),
                      row({ gap: 36 }, [
                        box(
                          {
                            anchor: "pdf",
                            padding: [8, 16],
                            fill: "bg",
                            stroke: { weight: 1, color: "border" },
                            radius: 4,
                          },
                          text("body", "PDF / PPTX"),
                        ),
                        box(
                          {
                            anchor: "mp4",
                            padding: [8, 16],
                            fill: "bg",
                            stroke: { weight: 1, color: "border" },
                            radius: 4,
                          },
                          text("body", "MP4 Video"),
                        ),
                      ]),
                    ]),
                  ),
                ),
              ),
            ]),
          ),
        ]),
      ),
    ),
    page(
      { id: "closing", fill: "bg" },
      box(
        { padding: 32 },
        stack({ gap: 18 }, [
          flex(
            1,
            box(
              {
                id: "closing-card",
                padding: 28,
                fill: "surface",
                radius: 6,
                valign: "center",
              },
              text("title", "Deterministic Multi-Format Delivery"),
            ),
          ),
        ]),
      ),
    ),
  ],
});
`;

    const storyboardTs = `
import { beat, scene, storyboard, target } from "f10-engine/video";

export default storyboard({
  scenes: [
    scene({
      pageId: "revenue",
      transition: { type: "fade", durationSec: 0.35 },
      beats: [
        beat({
          id: "rev-intro",
          caption: "FY26E ARR climbed 28% YoY to $420M.",
          audioFile: "rev-intro.wav",
          actions: [
            { effect: "reveal", target: target.node("rev-title") },
            { effect: "draw", target: target.node("rev-rule") },
            { effect: "revealChart", target: target.node("rev-chart") },
          ],
        }),
        beat({
          id: "rev-focus",
          caption: "FY26E adds $92M ARR (+28% YoY) on enterprise deals.",
          durationSec: 3.2,
          actions: [
            { effect: "draw", target: target.mark("rev-chart", { kind: "growthArrow", index: 0 }) },
            { effect: "highlight", target: target.bar("rev-chart", "FY26E"), until: "sceneEnd" },
          ],
        }),
      ],
    }),
    scene({
      pageId: "ops",
      transition: { type: "slide", direction: "left", durationSec: 0.35 },
      beats: [
        beat({
          id: "ops-intro",
          caption: "NRR reached 118% across enterprise deployments.",
          durationSec: 3.0,
          actions: [
            { effect: "reveal", target: target.node("ops-title") },
            { effect: "revealRows", target: target.node("ops-table") },
            { effect: "revealRows", target: target.node("ops-list") },
            { effect: "draw", target: target.node("ops-diag") },
          ],
        }),
        beat({
          id: "ops-focus",
          caption: "EBITDA hit $112M with unified MP4 delivery.",
          durationSec: 2.8,
          actions: [
            { effect: "highlight", target: target.tableBodyRow("ops-table", "EBITDA") },
            {
              effect: "highlight",
              target: target.diagramBusBranch("ops-diag", { fromAnchor: "hub" }, "mp4"),
            },
            { effect: "emphasisBox", target: target.node("ops-table") },
          ],
        }),
      ],
    }),
    scene({
      pageId: "closing",
      transition: "cut",
      beats: [
        beat({
          id: "close-summary",
          caption: "One deterministic TypeScript deck drives every output.",
          durationSec: 3.0,
          actions: [
            { effect: "reveal", target: target.node("closing-card") },
            {
              effect: "emphasisBox",
              rect: { x: 40, y: 80, width: 320, height: 60 },
              until: "sceneEnd",
            },
          ],
        }),
      ],
    }),
  ],
});
`;

    writeFileSync(join(dir, "slides.ts"), slidesTs, "utf8");
    writeFileSync(join(dir, "storyboard.ts"), storyboardTs, "utf8");
    writeFileSync(join(dir, "rev-intro.wav"), makeToneWav(24_000, 2.8));

    const runBin = (argv: readonly string[]): Promise<CaptureResult> =>
      new Promise<CaptureResult>((resolveRun, rejectRun) => {
        const child = spawn(process.execPath, [DIST_BIN_PATH, ...argv], {
          cwd: dir,
          stdio: ["ignore", "pipe", "pipe"],
        });
        let stdout = "";
        let stderr = "";
        child.stdout.setEncoding("utf8");
        child.stderr.setEncoding("utf8");
        child.stdout.on("data", (c: string) => {
          stdout += c;
        });
        child.stderr.on("data", (c: string) => {
          stderr += c;
        });
        child.once("error", rejectRun);
        child.once("close", (code) => {
          resolveRun({ exitCode: code ?? -1, stdout, stderr });
        });
      });

    // 1. f10 video check via built dist/node/bin.js
    const checkProc = await runBin(["video", "check", "slides.ts", "storyboard.ts", "-f", "json"]);
    expect(checkProc.exitCode, checkProc.stderr).toBe(0);
    expect(checkProc.stderr).toBe("");
    const checkJson = parseJsonOutput(checkProc.stdout);
    expect(checkJson.hasErrors).toBe(false);
    expect(checkJson.audio).toEqual({ totalBeats: 5, audioBeats: 1, silentBeats: 4 });
    expect(checkJson.spatial.summary.errorCount).toBe(0);
    expect(checkJson.spatial.summary.warningCount).toBe(0);
    expect(checkJson.video.errorCount).toBe(0);
    expect(checkJson.video.warningCount).toBe(0);
    expect(checkJson.video.unreferencedTargets).toEqual([]);
    expect(checkJson.video.scenes).toHaveLength(3);
    expect(checkJson.video.scenes[0]?.transition).toEqual({ type: "fade", durationSec: 0.35 });
    expect(checkJson.video.scenes[1]?.transition).toEqual({
      type: "slide",
      direction: "left",
      durationSec: 0.35,
    });
    expect(checkJson.video.scenes[2]?.transition).toEqual({ type: "cut" });

    const revIntro = checkJson.video.scenes[0]?.beats[0];
    expect(revIntro?.captionText).toContain("FY26E ARR");
    expect(revIntro?.audioFile).toBe("rev-intro.wav");
    expect(revIntro?.activeDurationSec).toBeCloseTo(2.8, 3);
    const revFocus = checkJson.video.scenes[0]?.beats[1];
    expect(revFocus?.captionText).toBe("FY26E adds $92M ARR (+28% YoY) on enterprise deals.");
    expect(revFocus?.audioFile).toBeUndefined();

    // 2. f10 video render --draft --srt --vtt via built dist/node/bin.js
    const renderProc = await runBin([
      "video",
      "render",
      "slides.ts",
      "storyboard.ts",
      "--draft",
      "-o",
      "out/briefing.mp4",
      "--srt",
      "out/briefing.srt",
      "--vtt",
      "out/briefing.vtt",
    ]);
    expect(renderProc.exitCode, renderProc.stderr).toBe(0);
    expect(renderProc.stderr).toContain("Rendering frames:");
    expect(renderProc.stderr).toContain("Finalizing MP4...");
    expect(renderProc.stdout).toContain(`Rendered ${join(dir, "out/briefing.mp4")}`);
    expect(renderProc.stdout).toContain("1280x720 @ 15fps, draft");
    expect(renderProc.stdout).toContain("warnings=0");
    expect(renderProc.stdout).toContain(`SRT: ${join(dir, "out/briefing.srt")} (5 cues)`);
    expect(renderProc.stdout).toContain(`VTT: ${join(dir, "out/briefing.vtt")} (5 cues)`);

    const outputPath = join(dir, "out/briefing.mp4");
    assertFaststartMoovBeforeMdat(outputPath);
    const probe = await probeMp4(outputPath);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.avgFrameRate).toBe("15/1");
    expect(probe.video.nbReadFrames).toBeGreaterThan(0);
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.video.colorRange).toBe("tv");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    const srtText = readFileSync(join(dir, "out/briefing.srt"), "utf8");
    const vttText = readFileSync(join(dir, "out/briefing.vtt"), "utf8");
    expect(vttText.startsWith("WEBVTT\n\n")).toBe(true);
    expect(srtText.match(/-->/g) ?? []).toHaveLength(5);
    expect(vttText.match(/-->/g) ?? []).toHaveLength(5);
    expect(srtText).toContain("FY26E adds $92M ARR (+28% YoY) on\nenterprise deals.");
    expect(vttText).toContain("rev-intro\n00:00:00.000 -->");
    expect(vttText).toContain("FY26E adds $92M ARR (+28% YoY) on\nenterprise deals.");
  }, 60_000);

  it("derives page-aspect default canvas dimensions on US Letter, 4:5, A4, extreme ratios, and supports storyboard.video overrides and draft downscaling", async () => {
    const dir = makeTempDir("f10-cli-vid-aspect-");
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Single-source portrait walkthrough.",
              durationSec: 0.4,
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.2 }],
            }),
          ],
        }),
      ],
    });
    const sbPath = join(dir, "sb.json");
    writeFileSync(sbPath, JSON.stringify(sb), "utf8");

    const cases = [
      {
        name: "letter",
        size: { width: 612, height: 792 },
        expectedFinal: { widthPx: 1080, heightPx: 1398, fps: 30 },
      },
      {
        name: "portrait4x5",
        size: { width: 540, height: 675 },
        expectedFinal: { widthPx: 1080, heightPx: 1350, fps: 30 },
      },
      {
        name: "a4",
        size: { width: 595.28, height: 841.89 },
        expectedFinal: { widthPx: 1080, heightPx: 1528, fps: 30 },
      },
      {
        name: "extreme",
        size: { width: 100, height: 2500 },
        expectedFinal: { widthPx: 654, heightPx: 16384, fps: 30 },
      },
    ] as const;

    for (const c of cases) {
      const slidesPath = join(dir, `${c.name}.json`);
      writeFileSync(slidesPath, JSON.stringify(makeCleanSlides({ pageSize: c.size })), "utf8");

      const checkRes = await captureCli(["video", "check", slidesPath, sbPath, "-f", "json"], {
        cwd: dir,
      });
      expect(checkRes.exitCode, c.name).toBe(0);
      expect(parseJsonOutput(checkRes.stdout).video.video).toEqual(c.expectedFinal);
    }

    // Explicit storyboard.video overrides derived page-aspect dimensions
    const letterPath = join(dir, "letter.json");
    const sbExplicitPath = join(dir, "sb-explicit.json");
    writeFileSync(
      sbExplicitPath,
      JSON.stringify(
        storyboard({
          video: { widthPx: 900, heightPx: 1398, fps: 30 },
          scenes: sb.scenes,
        }),
      ),
      "utf8",
    );
    const explicitRes = await captureCli(
      ["video", "check", letterPath, sbExplicitPath, "-f", "json"],
      { cwd: dir },
    );
    expect(explicitRes.exitCode).toBe(0);
    expect(parseJsonOutput(explicitRes.stdout).video.video).toEqual({
      widthPx: 900,
      heightPx: 1398,
      fps: 30,
    });

    const sbPresetPath = join(dir, "sb-1080p.json");
    writeFileSync(
      sbPresetPath,
      JSON.stringify(
        storyboard({
          video: "1080p",
          scenes: sb.scenes,
        }),
      ),
      "utf8",
    );
    const presetRes = await captureCli(["video", "check", letterPath, sbPresetPath, "-f", "json"], {
      cwd: dir,
    });
    expect(presetRes.exitCode).toBe(0);
    expect(parseJsonOutput(presetRes.stdout).video.video).toEqual({
      widthPx: 1920,
      heightPx: 1080,
      fps: 30,
    });

    // End-to-end draft render on US Letter -> 720x932 @ 15fps MP4 automatically
    const letterMp4 = join(dir, "letter-draft.mp4");
    const renderLetter = await captureCli(
      ["video", "render", letterPath, sbPath, "--draft", "-o", letterMp4],
      { cwd: dir },
    );
    expect(renderLetter.exitCode, renderLetter.stderr).toBe(0);
    expect(renderLetter.stdout).toContain("720x932 @ 15fps, draft");
    const letterProbe = await probeMp4(letterMp4);
    expect(letterProbe.video.width).toBe(720);
    expect(letterProbe.video.height).toBe(932);
    expect(letterProbe.video.rFrameRate).toBe("15/1");
  }, 60_000);

  it("resolves storyboard.music from storyboard dir on video check and video render (FFmpeg-free check, ducked music bed on render)", async () => {
    const dir = makeTempDir("f10-cli-music-");
    const subDir = join(dir, "deck");
    mkdirSync(subDir, { recursive: true });
    const slidesPath = join(subDir, "slides.json");
    const sbSubPath = join(subDir, "sb.json");
    const sbNoMusicPath = join(subDir, "sb-no-music.json");
    const sbMissingMusicPath = join(subDir, "sb-missing-music.json");
    const sbMusicPath = join(subDir, "sb-bed.wav");

    writeFileSync(slidesPath, JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(sbMusicPath, makeToneWav(48_000, 1.5), undefined);

    writeFileSync(
      sbSubPath,
      JSON.stringify(
        makeCliMusicStoryboard({
          musicFile: "sb-bed.wav",
          video: { widthPx: 320, heightPx: 180, fps: 15 },
        }),
      ),
      "utf8",
    );
    writeFileSync(
      sbNoMusicPath,
      JSON.stringify(makeCliMusicStoryboard({ video: { widthPx: 320, heightPx: 180, fps: 15 } })),
      "utf8",
    );
    writeFileSync(
      sbMissingMusicPath,
      JSON.stringify(makeCliMusicStoryboard({ musicFile: "missing-bed.mp3" })),
      "utf8",
    );

    // 1. Storyboard-relative music resolves from storyboard dir cleanly (FFmpeg-free)
    const chkSbMusic = await captureCli(
      ["video", "check", "deck/slides.json", "deck/sb.json", "-f", "json"],
      { cwd: dir },
    );
    expect(chkSbMusic.exitCode, chkSbMusic.stderr).toBe(0);
    expect(parseJsonOutput(chkSbMusic.stdout).musicPath).toBe(sbMusicPath);

    // 2. Missing storyboard music exits 2 with AUDIO_FILE_NOT_FOUND
    const chkMissing = await captureCli(
      ["video", "check", "deck/slides.json", "deck/sb-missing-music.json"],
      { cwd: dir },
    );
    expect(chkMissing.exitCode).toBe(2);
    expect(chkMissing.stderr).toContain("AUDIO_FILE_NOT_FOUND");

    const renderMissing = await captureCli(
      [
        "video",
        "render",
        "deck/slides.json",
        "deck/sb-missing-music.json",
        "-o",
        "never-music.mp4",
      ],
      { cwd: dir },
    );
    expect(renderMissing.exitCode).toBe(2);
    expect(renderMissing.stderr).toContain("AUDIO_FILE_NOT_FOUND");

    // 3. Render with storyboard.music appends `| music=<basename>`; without music omits it
    const outMusicMp4 = join(dir, "render-music.mp4");
    const renderMusic = await captureCli(
      ["video", "render", "deck/slides.json", "deck/sb.json", "--draft", "-o", outMusicMp4],
      { cwd: dir },
    );
    expect(renderMusic.exitCode, renderMusic.stderr).toBe(0);
    expect(renderMusic.stdout).toMatch(/Audio: .* \| music=sb-bed\.wav\n/);

    const outNoMusicMp4 = join(dir, "render-no-music.mp4");
    const renderNoMusic = await captureCli(
      [
        "video",
        "render",
        "deck/slides.json",
        "deck/sb-no-music.json",
        "--draft",
        "-o",
        outNoMusicMp4,
      ],
      { cwd: dir },
    );
    expect(renderNoMusic.exitCode, renderNoMusic.stderr).toBe(0);
    expect(renderNoMusic.stdout).not.toContain("music=");
  }, 60_000);

  it("gates music and beat WAV reads in f10 video check behind broken slides, broken targets, and duplicate beat.id (Scenario 6)", async () => {
    const dir = makeTempDir("f10-cli-check-gate-");
    const baseTheme = theme({
      colors: { bg: "#ffffff", ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: { body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" } },
    });

    const cleanDoc = document({
      defaultPageSize: { width: 400, height: 225 },
      defaultTheme: "t",
      themes: { t: baseTheme },
      pages: [
        page({
          id: "p1",
          root: box({
            padding: 16,
            child: text("body", "Clean slide", { id: "title" }),
          }),
        }),
      ],
    });
    const overflowDoc = document({
      defaultPageSize: { width: 400, height: 225 },
      defaultTheme: "t",
      themes: { t: baseTheme },
      pages: [
        page({
          id: "p1",
          root: box({
            width: 30,
            height: 8,
            child: text("body", "This long line definitely overflows the tiny box.", {
              id: "title",
            }),
          }),
        }),
      ],
    });

    writeFileSync(join(dir, "clean-slides.json"), JSON.stringify(cleanDoc), "utf8");
    writeFileSync(join(dir, "overflow-slides.json"), JSON.stringify(overflowDoc), "utf8");

    // 1. Raw JSON storyboard with duplicate beat.id + missing music + missing audioFile
    writeFileSync(
      join(dir, "dup-beats.json"),
      JSON.stringify({
        music: { file: "missing-bed.mp3" },
        scenes: [
          {
            pageId: "p1",
            beats: [
              { id: "dup", caption: "First beat.", audioFile: "missing-1.wav" },
              { id: "dup", caption: "Second beat.", audioFile: "missing-2.wav" },
            ],
          },
        ],
      }),
      "utf8",
    );

    // 2. Storyboard referencing an unknown target + missing music + missing audioFile
    writeFileSync(
      join(dir, "bad-target.json"),
      JSON.stringify({
        music: { file: "missing-bed.mp3" },
        scenes: [
          {
            pageId: "p1",
            beats: [
              {
                id: "b1",
                caption: "Targeting nonexistent node.",
                audioFile: "missing-1.wav",
                actions: [{ effect: "reveal", target: target.node("does-not-exist") }],
              },
            ],
          },
        ],
      }),
      "utf8",
    );

    // 3. Valid storyboard with missing music + missing audioFile paired with overflowing slides
    writeFileSync(
      join(dir, "valid-sb.json"),
      JSON.stringify({
        music: { file: "missing-bed.mp3" },
        scenes: [
          {
            pageId: "p1",
            beats: [
              { id: "b1", caption: "Valid beat on overflowing slide.", audioFile: "missing-1.wav" },
            ],
          },
        ],
      }),
      "utf8",
    );

    const dupRes = await captureCli(
      ["video", "check", "clean-slides.json", "dup-beats.json", "-f", "json"],
      { cwd: dir },
    );
    expect(dupRes.exitCode, dupRes.stderr).toBe(1);
    const dupJson = parseJsonOutput(dupRes.stdout);
    expect(Object.hasOwn(dupJson, "audio")).toBe(false);
    expect(Object.hasOwn(dupJson, "musicPath")).toBe(false);
    expect(dupJson.video.diagnostics.some((d) => d.code === "INVALID_BEAT_TIMING")).toBe(true);
    expect(dupJson.video.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(false);

    const badTargetRes = await captureCli(
      ["video", "check", "clean-slides.json", "bad-target.json", "-f", "json"],
      { cwd: dir },
    );
    expect(badTargetRes.exitCode, badTargetRes.stderr).toBe(1);
    const badTargetJson = parseJsonOutput(badTargetRes.stdout);
    expect(Object.hasOwn(badTargetJson, "audio")).toBe(false);
    expect(Object.hasOwn(badTargetJson, "musicPath")).toBe(false);
    expect(badTargetJson.video.diagnostics.some((d) => d.code === "UNKNOWN_TARGET")).toBe(true);
    expect(badTargetJson.video.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(
      false,
    );

    const overflowRes = await captureCli(
      ["video", "check", "overflow-slides.json", "valid-sb.json", "-f", "json"],
      { cwd: dir },
    );
    expect(overflowRes.exitCode, overflowRes.stderr).toBe(1);
    const overflowJson = parseJsonOutput(overflowRes.stdout);
    expect(Object.hasOwn(overflowJson, "audio")).toBe(false);
    expect(Object.hasOwn(overflowJson, "musicPath")).toBe(false);
    expect(overflowJson.spatial.diagnostics.some((d) => d.code === "OVERFLOW")).toBe(true);
    expect(overflowJson.video.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(
      false,
    );
  });

  it("forwards CliIo.signal to video check/render as VIDEO_ABORTED (Scenario 7) and exits 143 on single SIGTERM while reading stdin", async () => {
    const dir = makeTempDir("f10-cli-signal-");
    const baseTheme = theme({
      colors: { bg: "#ffffff", ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: { body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" } },
    });
    const cleanDoc = document({
      defaultPageSize: { width: 400, height: 225 },
      defaultTheme: "t",
      themes: { t: baseTheme },
      pages: [page({ id: "p1", root: text("body", "Hello", { id: "t1" }) })],
    });
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [beat({ id: "b1", caption: "Signal test.", durationSec: 1.0 })],
        }),
      ],
    });
    writeFileSync(join(dir, "slides.json"), JSON.stringify(cleanDoc), "utf8");
    writeFileSync(join(dir, "sb.json"), JSON.stringify(sb), "utf8");

    const preAborted = new AbortController();
    preAborted.abort(new Error("user cancelled"));

    const checkAborted = await captureCli(["video", "check", "slides.json", "sb.json"], {
      cwd: dir,
      signal: preAborted.signal,
    });
    expect(checkAborted.exitCode).toBe(2);
    expect(checkAborted.stderr).toContain("error[VIDEO_ABORTED]:");

    const renderAborted = await captureCli(
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4"],
      { cwd: dir, signal: preAborted.signal },
    );
    expect(renderAborted.exitCode).toBe(2);
    expect(renderAborted.stderr).toContain("error[VIDEO_ABORTED]:");

    // Real bin.js subprocess reading stdin (`f10 check -`) must exit 143 promptly on a single SIGTERM.
    // Synchronize via an IPC preload hook that fires only after `readDefaultStdin()` has attached
    // its stdin/abort listeners (and `bin.js` has registered its SIGTERM handler), avoiding fixed-sleep races.
    const readyHookPath = join(dir, "stdin-ready-hook.mjs");
    writeFileSync(
      readyHookPath,
      [
        "let signaled = false;",
        'process.stdin.on("newListener", (event) => {',
        '  if (!signaled && event === "data") {',
        "    signaled = true;",
        "    setImmediate(() => {",
        '      process.send?.("ready", undefined, undefined, () => {',
        "        process.disconnect?.();",
        "      });",
        "    });",
        "  }",
        "});",
        "",
      ].join("\n"),
      "utf8",
    );
    const child = spawn(
      process.execPath,
      ["--import", pathToFileURL(readyHookPath).href, DIST_BIN_PATH, "check", "-"],
      {
        cwd: dir,
        stdio: ["pipe", "pipe", "pipe", "ipc"],
      },
    );
    const exitPromise = new Promise<{ readonly exited: true; readonly code: number | null }>(
      (resolveExit) => {
        child.once("exit", (code) => resolveExit({ exited: true, code }));
      },
    );
    const readyState = await Promise.race([
      new Promise<"ready">((resolveReady) => {
        const onMessage = (msg: unknown): void => {
          if (msg === "ready") {
            child.off("message", onMessage);
            resolveReady("ready");
          }
        };
        child.on("message", onMessage);
      }),
      exitPromise.then(() => "exited" as const),
      new Promise<"timeout">((resolveTimeout) => {
        setTimeout(() => resolveTimeout("timeout"), 5_000);
      }),
    ]);
    if (readyState === "ready") {
      child.kill("SIGTERM");
    } else if (readyState === "timeout") {
      child.kill("SIGKILL");
    }
    expect(readyState).toBe("ready");

    const result = await Promise.race([
      exitPromise,
      new Promise<{ readonly exited: false }>((resolveTimeout) => {
        setTimeout(() => resolveTimeout({ exited: false }), 4_000);
      }),
    ]);
    if (!result.exited) {
      child.kill("SIGKILL");
      await exitPromise;
    }
    expect(result).toEqual({ exited: true, code: 143 });
  }, 15_000);
});
