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
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import {
  assetFile,
  box,
  builtDocument,
  document,
  image,
  page,
  text,
  theme,
} from "../../src/index.js";
import { CliUsageError, formatHelp, parseCliArgs } from "../../src/node/cli/args.js";
import { formatError } from "../../src/node/cli/format.js";
import { runCli } from "../../src/node/cli/index.js";
import type {
  CliIo,
  VideoCheckJsonOutput,
  VideoRenderJsonOutput,
} from "../../src/node/cli/index.js";
import { VideoError } from "../../src/node/video/errors.js";
import type { FetchLike } from "../../src/node/video/tts.js";
import { encodeWavPcm16 } from "../../src/node/video/wav.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";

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
    readonly env?: Readonly<Record<string, string | undefined>>;
    readonly fetch?: FetchLike;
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
    ...(opts.env !== undefined ? { env: opts.env } : {}),
    ...(opts.fetch !== undefined ? { fetch: opts.fetch } : {}),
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

function makeCliMusicStoryboard(musicFile?: string) {
  return storyboard({
    ...(musicFile !== undefined ? { music: { file: musicFile, duckDb: -12 } } : {}),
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
  const durationSource: unknown = Reflect.get(value, "durationSource");
  const spatial: unknown = Reflect.get(value, "spatial");
  const video: unknown = Reflect.get(value, "video");
  return (
    typeof hasErrors === "boolean" &&
    (durationSource === "audio" || durationSource === "estimate") &&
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

describe("Scenario 8: f10 video check CLI (--estimate, cached/mocked TTS, prerecorded, text/json, FFmpeg-free, exit codes 0/1/2)", () => {
  it("routes help topics and parses/rejects video check CLI grammar cleanly", async () => {
    const dir = makeTempDir("f10-cli-vid-help-");

    expect(formatHelp("main")).toContain("video <subcommand>");
    expect(formatHelp("video")).toContain("check <slides> <storyboard>");
    expect(formatHelp("video-check")).toContain("--estimate");
    expect(formatHelp("video-check")).toContain("--warn-unreferenced-targets");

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

    // Usage errors -> CliUsageError & exit 2
    for (const badArgs of [
      ["video", "unknown"],
      ["video", "-h", "unknown"],
      ["video", "-h", "check", "extra"],
      ["video", "check"],
      ["video", "check", "slides.json"],
      ["video", "check", "slides.json", "sb.json", "extra"],
      ["video", "check", "-", "-"],
      ["video", "check", "slides.json", "sb.json", "--offline", "--estimate"],
      ["video", "check", "slides.json", "sb.json", "--preset", "4kMagic"],
      ["video", "check", "slides.json", "sb.json", "--width", "1920.5"],
      ["video", "check", "slides.json", "sb.json", "--height", "abc"],
      ["video", "check", "slides.json", "sb.json", "--fps", "30e0"],
      ["video", "check", "slides.json", "sb.json", "--concurrency", "0"],
      ["video", "check", "slides.json", "sb.json", "--cache-dir", "   "],
      ["video", "check", "slides.json", "sb.json", "--format", "xml"],
    ]) {
      expect(() => parseCliArgs(badArgs), badArgs.join(" ")).toThrowError(CliUsageError);
      const res = await captureCli(badArgs, { cwd: dir });
      expect(res.exitCode, badArgs.join(" ")).toBe(2);
      expect(res.stdout).toBe("");
      expect(res.stderr).toMatch(/^error: /);
    }

    // Ensure unknown subcommand under -h is single-quoted (no double quotes)
    const helpUnknown = await captureCli(["video", "-h", "foo"], { cwd: dir });
    expect(helpUnknown.exitCode).toBe(2);
    expect(helpUnknown.stderr).toBe(
      'error: unknown video subcommand "foo" (expected "check" or "render")\n',
    );

    // VideoError formatting check
    expect(formatError(new VideoError("TTS_CACHE_MISS", "cache miss"))).toBe(
      "error[TTS_CACHE_MISS]: cache miss\n",
    );
  });

  it("checks clean & warnings-only JSON, TS modules, and stdin with --estimate (text & json, exit 0)", async () => {
    const dir = makeTempDir("f10-cli-vid-est-");
    const slidesJsonPath = join(dir, "slides.json");
    const sbJsonPath = join(dir, "storyboard.json");
    const sbTsPath = join(dir, "storyboard.ts");

    writeFileSync(slidesJsonPath, JSON.stringify(makeCleanSlides()), "utf8");
    const sb = storyboard({
      voice: { provider: "gemini", voiceId: "Kore" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Welcome to our quarterly update.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(sbJsonPath, JSON.stringify(sb), "utf8");
    writeFileSync(sbTsPath, `export default () => (${JSON.stringify(sb)});\n`, "utf8");

    // 1. Clean --estimate text (also passing Node's process.env directly)
    const textRun = await captureCli(
      ["video", "check", "slides.json", "storyboard.json", "--estimate"],
      { cwd: dir, env: process.env },
    );
    expect(textRun.exitCode).toBe(0);
    expect(textRun.stderr).toBe("");
    expect(textRun.stdout).toContain("Video Audit [OK] 1920x1080 @ 30fps");

    // 2. Clean --estimate --preset 720pDraft --format json with TS module
    const jsonRun = await captureCli(
      [
        "video",
        "check",
        "slides.json",
        "storyboard.ts",
        "--estimate",
        "--preset",
        "720pDraft",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(jsonRun.exitCode).toBe(0);
    expect(jsonRun.stderr).toBe("");
    expect(jsonRun.stdout.endsWith("\n")).toBe(true);
    const parsed = parseJsonOutput(jsonRun.stdout);
    expect(parsed.hasErrors).toBe(false);
    expect(parsed.durationSource).toBe("estimate");
    expect(parsed.video.video).toEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(Object.hasOwn(parsed, "audio")).toBe(false);

    // 3. Stdin "-" for storyboard input
    const stdinRun = await captureCli(
      ["video", "check", "slides.json", "-", "--estimate", "--format", "json"],
      { cwd: dir, stdin: JSON.stringify(sb) },
    );
    expect(stdinRun.exitCode).toBe(0);
    expect(parseJsonOutput(stdinRun.stdout).hasErrors).toBe(false);

    // 4. Scenario 6: Unused named nodes populate report.unreferencedTargets with 0 warnings by default,
    //    and emit UNREFERENCED_TARGET warnings only when --warn-unreferenced-targets is passed (exit 0).
    const warnSlidesPath = join(dir, "slides-warn.json");
    writeFileSync(warnSlidesPath, JSON.stringify(makeCleanSlides({ extraUnusedId: true })), "utf8");
    const defaultUnusedRun = await captureCli(
      ["video", "check", "slides-warn.json", "storyboard.json", "--estimate", "-f", "json"],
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

    const optInWarnRun = await captureCli(
      [
        "video",
        "check",
        "slides-warn.json",
        "storyboard.json",
        "--estimate",
        "--warn-unreferenced-targets",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(optInWarnRun.exitCode).toBe(0);
    const optInWarnJson = parseJsonOutput(optInWarnRun.stdout);
    expect(optInWarnJson.hasErrors).toBe(false);
    expect(optInWarnJson.video.warningCount).toBeGreaterThan(0);
    expect(optInWarnJson.video.unreferencedTargets).toEqual([
      { pageId: "slide1", nodeId: "unusedBox" },
    ]);
    expect(optInWarnJson.video.diagnostics.some((d) => d.code === "UNREFERENCED_TARGET")).toBe(
      true,
    );
  });

  it("handles mocked cold TTS progress on stderr, warm --offline cache hits, --offline cache miss (exit 2), and separate slides/storyboard baseDirs", async () => {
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

    // Storyboard with one pre-recorded beat rooted in storyDir + one OpenAI TTS beat
    writeFileSync(join(storyDir, "prerec.wav"), makeToneWav(24_000, 0.8));
    const sb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Pre-recorded clip.",
              audioFile: "prerec.wav",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
            beat({ id: "b1", caption: "Synthesized narration beat." }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "story.json"), JSON.stringify(sb), "utf8");

    const ttsWav = makeToneWav(24_000, 1.0);
    let fetchCalls = 0;
    const mockFetch: FetchLike = () => {
      fetchCalls += 1;
      return Promise.resolve(
        new Response(ttsWav, { status: 200, headers: { "content-type": "audio/wav" } }),
      );
    };

    // Cold run: progress goes to stderr, stdout is pure valid JSON
    const cold = await captureCli(
      ["video", "check", "slides/deck.json", "story/story.json", "-f", "json"],
      { cwd: root, env: { OPENAI_API_KEY: "sk-cli-test" }, fetch: mockFetch },
    );
    expect(cold.exitCode).toBe(0);
    expect(fetchCalls).toBe(1);
    expect(cold.stderr).toContain('Synthesizing beat "b1"');
    expect(cold.stderr).toContain('Synthesized beat "b1"');
    const coldJson = parseJsonOutput(cold.stdout);
    expect(coldJson.durationSource).toBe("audio");
    expect(coldJson.audio?.synthesized).toBe(1);
    expect(coldJson.audio?.prerecorded).toBe(1);
    expect(coldJson.audio?.cacheDir).toBe(join(storyDir, ".f10-cache/tts"));

    // Warm run under --offline: 0 fetch calls, 0 stderr!
    let warmFetch = 0;
    const warm = await captureCli(
      ["video", "check", "slides/deck.json", "story/story.json", "--offline", "-f", "json"],
      {
        cwd: root,
        env: {},
        fetch: () => {
          warmFetch += 1;
          return Promise.reject(new Error("no network in offline mode"));
        },
      },
    );
    expect(warm.exitCode).toBe(0);
    expect(warmFetch).toBe(0);
    expect(warm.stderr).toBe("");
    const warmJson = parseJsonOutput(warm.stdout);
    expect(warmJson.audio?.cacheHits).toBe(1);
    expect(warmJson.audio?.synthesized).toBe(0);

    // Offline cache miss with empty custom --cache-dir -> exit 2 with error[TTS_CACHE_MISS]
    const miss = await captureCli(
      [
        "video",
        "check",
        "slides/deck.json",
        "story/story.json",
        "--offline",
        "--cache-dir",
        "empty-cache",
      ],
      { cwd: root, env: {}, fetch: mockFetch },
    );
    expect(miss.exitCode).toBe(2);
    expect(miss.stdout).toBe("");
    expect(miss.stderr).toContain("error[TTS_CACHE_MISS]:");

    // Missing API key on cold cache -> exit 2 with error[TTS_AUTH_MISSING]
    const noAuth = await captureCli(
      ["video", "check", "slides/deck.json", "story/story.json", "--cache-dir", "no-auth-cache"],
      { cwd: root, env: {}, fetch: mockFetch },
    );
    expect(noAuth.exitCode).toBe(2);
    expect(noAuth.stderr).toContain("error[TTS_AUTH_MISSING]:");
  });

  it("exits 1 and surfaces spatial Pass 3 errors, temporal errors, and odd --width in one pass", async () => {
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
              actions: [{ effect: "reveal", target: target.node("missingNode") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "sb-errors.json"), JSON.stringify(sbErrors), "utf8");

    const textFail = await captureCli(
      ["video", "check", "overflow.json", "sb-errors.json", "--estimate"],
      { cwd: dir },
    );
    expect(textFail.exitCode).toBe(1);
    expect(textFail.stderr).toBe("");
    expect(textFail.stdout).toMatch(/^Spatial Diagnostics \(\d+\):\n/);
    expect(textFail.stdout).toContain("`OVERFLOW`");
    expect(textFail.stdout).toContain("\n\nVideo Audit [FAIL]");
    expect(textFail.stdout).toContain("[UNKNOWN_TARGET]");

    // Odd --width 1921 flows into validateVideoConfig and exits 1 (not usage exit 2!)
    writeFileSync(join(dir, "clean.json"), JSON.stringify(makeCleanSlides()), "utf8");
    const sbClean = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Valid caption.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "sb-clean.json"), JSON.stringify(sbClean), "utf8");

    const oddWidth = await captureCli(
      [
        "video",
        "check",
        "clean.json",
        "sb-clean.json",
        "--estimate",
        "--width",
        "1921",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(oddWidth.exitCode).toBe(1);
    const oddJson = parseJsonOutput(oddWidth.stdout);
    expect(oddJson.hasErrors).toBe(true);
    expect(oddJson.video.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG")).toBe(true);

    // Exit 2 on Pass 1-2 F10Error, malformed storyboard JSON, bad module extension, and VideoError thrown from TS module
    writeFileSync(join(dir, "bad-doc.json"), JSON.stringify({ pages: [] }), "utf8");
    const pass1Fail = await captureCli(
      ["video", "check", "bad-doc.json", "sb-clean.json", "--estimate"],
      { cwd: dir },
    );
    expect(pass1Fail.exitCode).toBe(2);
    expect(pass1Fail.stderr).toMatch(/^error\[[A-Z_]+\]/);

    writeFileSync(join(dir, "bad-sb.json"), JSON.stringify({ scenes: "nope" }), "utf8");
    const badSb = await captureCli(["video", "check", "clean.json", "bad-sb.json", "--estimate"], {
      cwd: dir,
    });
    expect(badSb.exitCode).toBe(2);
    expect(badSb.stderr).toContain("error[INVALID_VALUE]");

    const badExt = await captureCli(["video", "check", "clean.json", "story.yaml", "--estimate"], {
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
    const modVideoErr = await captureCli(
      ["video", "check", "clean.json", "throw-video-err.ts", "--estimate"],
      { cwd: dir },
    );
    expect(modVideoErr.exitCode).toBe(2);
    expect(modVideoErr.stderr).toBe("error[AUDIO_FILE_NOT_FOUND]: custom video failure\n");
  });

  it("runs built dist/node/bin.js cleanly with PATH='' (100% FFmpeg-free)", async () => {
    const dir = makeTempDir("f10-cli-vid-bin-");
    writeFileSync(join(dir, "slides.json"), JSON.stringify(makeCleanSlides()), "utf8");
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
                  actions: [{ effect: "reveal", target: target.node("hero") }],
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
        [DIST_BIN_PATH, "video", "check", "slides.json", "story.json", "--estimate", "-f", "json"],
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
    expect(parsed.durationSource).toBe("estimate");
  });
});

function isVideoRenderJsonOutput(value: unknown): value is VideoRenderJsonOutput {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return false;
  }
  return (
    typeof Reflect.get(value, "outputPath") === "string" &&
    typeof Reflect.get(value, "byteLength") === "number" &&
    typeof Reflect.get(value, "totalFrames") === "number" &&
    typeof Reflect.get(value, "warningCount") === "number" &&
    (Reflect.get(value, "quality") === "final" || Reflect.get(value, "quality") === "draft")
  );
}

function parseRenderJsonOutput(raw: string): VideoRenderJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isVideoRenderJsonOutput(parsed)) {
    throw new Error("expected VideoRenderJsonOutput");
  }
  return parsed;
}

describe("Scenario 8 (Increment 6): f10 video render CLI grammar, --draft scaling, JSON/text output, separate baseDirs, and exit codes 0/1/2", () => {
  it("routes video render help topics, parses --draft scaling & overrides, and rejects invalid CLI grammar with exit 2", async () => {
    const dir = makeTempDir("f10-cli-vrender-help-");

    expect(formatHelp("video")).toContain("render <slides> <storyboard> -o <path>");
    expect(formatHelp("video-render")).toContain("--draft");
    expect(formatHelp("video-render")).toContain("--warn-unreferenced-targets");
    expect(formatHelp("video-render")).toContain("--workers");
    expect(formatHelp("video-render")).toContain("--max-in-flight");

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

    // Verify --draft parsing with/without --preset and explicit --fps overrides
    const draftAuto = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--draft",
    ]);
    expect(draftAuto).toMatchObject({
      kind: "video-render",
      quality: "draft",
      warnUnreferencedTargets: false,
    });
    expect("video" in draftAuto && draftAuto.video !== undefined).toBe(false);

    const renderWarnFlag = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--warn-unreferenced-targets",
    ]);
    expect(renderWarnFlag).toMatchObject({
      kind: "video-render",
      warnUnreferencedTargets: true,
    });

    const draftVertical = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--draft",
      "--preset",
      "vertical1080p",
    ]);
    expect(draftVertical).toMatchObject({
      kind: "video-render",
      quality: "draft",
      video: { widthPx: 720, heightPx: 1280, fps: 15 },
    });

    const draftOverrideFps = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--draft",
      "--fps",
      "24",
    ]);
    expect(draftOverrideFps).toMatchObject({
      kind: "video-render",
      quality: "draft",
      videoOverrides: { fps: 24 },
    });
    expect("video" in draftOverrideFps && draftOverrideFps.video !== undefined).toBe(false);

    const draftPresetOverrideFps = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--draft",
      "--preset",
      "1080p",
      "--fps",
      "24",
    ]);
    expect(draftPresetOverrideFps).toMatchObject({
      kind: "video-render",
      quality: "draft",
      video: { widthPx: 1280, heightPx: 720, fps: 24 },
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
    ]);
    expect(distinctParentPaths).toMatchObject({
      kind: "video-render",
      output: "../out.mp4",
      srt: "../../out.mp4",
    });

    const distinctParentVtt = parseCliArgs([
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
    expect(distinctParentVtt).toMatchObject({
      kind: "video-render",
      output: "../out.mp4",
      srt: "../../out.mp4",
      vtt: "../../../out.mp4",
    });

    // Usage errors -> CliUsageError & exit 2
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
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--ffmpeg", "   "],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--offline", "--estimate"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--workers", "0"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--max-in-flight", "0"],
      ["video", "render", "slides.json", "sb.json", "-o", "out.mp4", "--concurrency", "0"],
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

  it("renders --estimate --draft with JSON/text stdout, progress/--quiet stderr, sidecars, and separate slides/storyboard baseDirs", async () => {
    const root = makeTempDir("f10-cli-vrender-e2e-");
    const slidesDir = join(root, "slides");
    const storyDir = join(root, "story");
    mkdirSync(slidesDir, { recursive: true });
    mkdirSync(storyDir, { recursive: true });

    // Slides BuiltDocument with assetFile rooted in slidesDir + unused node for advisory warning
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

    // Pre-recorded WAV rooted in storyDir
    writeFileSync(join(storyDir, "clip.wav"), makeToneWav(24_000, 0.8));
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Separate directory narration.",
              audioFile: "clip.wav",
              pauseAfter: 0.2,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.3 }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(storyDir, "story.json"), JSON.stringify(sb), "utf8");

    // 1. Render with separate slides/story dirs + --format json + --srt + --vtt (progress on stderr, pure JSON on stdout)
    const jsonRes = await captureCli(
      [
        "video",
        "render",
        "slides/deck.json",
        "story/story.json",
        "-o",
        "out/video.mp4",
        "--srt",
        "out/video.srt",
        "--vtt",
        "out/video.vtt",
        "--draft",
        "--width",
        "320",
        "--height",
        "180",
        "--workers",
        "2",
        "-f",
        "json",
      ],
      { cwd: root },
    );
    expect(jsonRes.exitCode).toBe(0);
    expect(jsonRes.stderr).toContain("Rendering frames:");
    expect(jsonRes.stdout.endsWith("\n")).toBe(true);
    const parsed = parseRenderJsonOutput(jsonRes.stdout);
    expect(parsed.outputPath).toBe(join(root, "out/video.mp4"));
    expect(parsed.srtPath).toBe(join(root, "out/video.srt"));
    expect(parsed.vttPath).toBe(join(root, "out/video.vtt"));
    expect(parsed.captionCueCount).toBe(1);
    expect(parsed.video).toEqual({ widthPx: 320, heightPx: 180, fps: 15 });
    expect(parsed.quality).toBe("draft");
    expect(parsed.durationSource).toBe("audio");
    expect(parsed.audio?.prerecorded).toBe(1);

    assertFaststartMoovBeforeMdat(parsed.outputPath);
    const probe = await probeMp4(parsed.outputPath);
    expect(probe.video.width).toBe(320);
    expect(probe.video.height).toBe(180);
    expect(probe.video.nbReadFrames).toBe(parsed.totalFrames);
    expect(readFileSync(join(root, "out/video.srt"), "utf8")).toContain(
      "Separate directory narration.",
    );
    expect(readFileSync(join(root, "out/video.vtt"), "utf8")).toContain("WEBVTT");

    // 2. --estimate --quiet suppresses all stderr progress while emitting text summary on stdout
    const quietRes = await captureCli(
      [
        "video",
        "render",
        "slides/deck.json",
        "story/story.json",
        "-o",
        "out/quiet.mp4",
        "--draft",
        "--width",
        "240",
        "--height",
        "136",
        "--estimate",
        "--workers",
        "1",
        "-q",
      ],
      { cwd: root },
    );
    expect(quietRes.exitCode).toBe(0);
    expect(quietRes.stderr).toBe("");
    expect(quietRes.stdout).toContain("Rendered ");
    expect(quietRes.stdout).toContain("240x136 @ 15fps, draft");
    expect(existsSync(join(root, "out/quiet.mp4"))).toBe(true);
  }, 20_000);

  it("exits 1 on blocked spatial/temporal/caption errors and exits 2 on missing FFmpeg, F10_FFMPEG_PATH, --offline cache miss, and Pass 1 errors", async () => {
    const dir = makeTempDir("f10-cli-vrender-codes-");
    writeFileSync(join(dir, "clean.json"), JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(
      join(dir, "overflow.json"),
      JSON.stringify(makeCleanSlides({ overflow: true })),
      "utf8",
    );
    const cleanSb = storyboard({
      voice: { provider: "openai", voiceId: "alloy" },
      scenes: [
        scene({
          pageId: "slide1",
          beats: [
            beat({
              id: "b0",
              caption: "Clean beat.",
              actions: [{ effect: "reveal", target: target.node("hero") }],
            }),
          ],
        }),
      ],
    });
    writeFileSync(join(dir, "clean-sb.json"), JSON.stringify(cleanSb), "utf8");

    // Exit 1 (text): spatial OVERFLOW -> empty stdout, error[VIDEO_RENDER_BLOCKED] + spatial diagnostics on stderr
    const blockedText = await captureCli(
      ["video", "render", "overflow.json", "clean-sb.json", "-o", "never/out.mp4", "--estimate"],
      { cwd: dir },
    );
    expect(blockedText.exitCode).toBe(1);
    expect(blockedText.stdout).toBe("");
    expect(blockedText.stderr).toContain("error[VIDEO_RENDER_BLOCKED]:");
    expect(blockedText.stderr).toContain("`OVERFLOW`");
    expect(existsSync(join(dir, "never"))).toBe(false);

    // Exit 1 (json): odd --width 1921 -> empty stdout, valid VideoCheckJsonOutput on stderr
    const blockedJson = await captureCli(
      [
        "video",
        "render",
        "clean.json",
        "clean-sb.json",
        "-o",
        "never-odd/out.mp4",
        "--estimate",
        "--width",
        "1921",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(blockedJson.exitCode).toBe(1);
    expect(blockedJson.stdout).toBe("");
    const blockedPayload = parseJsonOutput(blockedJson.stderr);
    expect(blockedPayload.hasErrors).toBe(true);
    expect(blockedPayload.video.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG")).toBe(
      true,
    );

    // Exit 2: F10_FFMPEG_PATH env fallback pointing to a relative missing binary
    const envMissingFfmpeg = await captureCli(
      [
        "video",
        "render",
        "clean.json",
        "clean-sb.json",
        "-o",
        "out.mp4",
        "--draft",
        "--width",
        "160",
        "--height",
        "90",
        "--estimate",
        "--workers",
        "1",
        "-q",
      ],
      { cwd: dir, env: { F10_FFMPEG_PATH: "./missing-ffmpeg-bin" } },
    );
    expect(envMissingFfmpeg.exitCode).toBe(2);
    expect(envMissingFfmpeg.stdout).toBe("");
    expect(envMissingFfmpeg.stderr).toContain("error[FFMPEG_NOT_FOUND]:");

    // Exit 2: --ffmpeg overrides F10_FFMPEG_PATH (fake script exiting 42)
    const fakeBin = join(dir, "fake-ffmpeg.sh");
    writeFileSync(fakeBin, `#!/bin/sh\necho "cli fake fail" >&2\nexit 42\n`, "utf8");
    chmodSync(fakeBin, 0o755);
    const cliOverrideFfmpeg = await captureCli(
      [
        "video",
        "render",
        "clean.json",
        "clean-sb.json",
        "-o",
        "out2.mp4",
        "--draft",
        "--width",
        "160",
        "--height",
        "90",
        "--estimate",
        "--workers",
        "1",
        "--ffmpeg",
        "./fake-ffmpeg.sh",
        "-q",
      ],
      { cwd: dir, env: { F10_FFMPEG_PATH: "ffmpeg" } },
    );
    expect(cliOverrideFfmpeg.exitCode).toBe(2);
    expect(cliOverrideFfmpeg.stdout).toBe("");
    expect(cliOverrideFfmpeg.stderr).toContain("error[FFMPEG_FAILED]:");
    expect(cliOverrideFfmpeg.stderr).toContain("cli fake fail");

    // Exit 2: --offline cache miss -> TTS_CACHE_MISS
    const offlineMiss = await captureCli(
      [
        "video",
        "render",
        "clean.json",
        "clean-sb.json",
        "-o",
        "out3.mp4",
        "--offline",
        "--cache-dir",
        "empty-cache",
      ],
      { cwd: dir, env: {} },
    );
    expect(offlineMiss.exitCode).toBe(2);
    expect(offlineMiss.stdout).toBe("");
    expect(offlineMiss.stderr).toContain("error[TTS_CACHE_MISS]:");

    // Exit 2: Pass 1 schema error
    writeFileSync(join(dir, "bad.json"), JSON.stringify({ pages: [] }), "utf8");
    const pass1Fail = await captureCli(
      ["video", "render", "bad.json", "clean-sb.json", "-o", "out4.mp4", "--estimate"],
      { cwd: dir },
    );
    expect(pass1Fail.exitCode).toBe(2);
    expect(pass1Fail.stdout).toBe("");
    expect(pass1Fail.stderr).toMatch(/^error\[[A-Z_]+\]/);
  });

  it("executes end-to-end f10 video render via built dist/node/bin.js subprocess", async () => {
    const dir = makeTempDir("f10-cli-vrender-bin-");
    writeFileSync(join(dir, "slides.json"), JSON.stringify(makeCleanSlides()), "utf8");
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
                  caption: "Subprocess render verified.",
                  durationSec: 0.4,
                  pauseAfter: 0.1,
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
          "--width",
          "240",
          "--height",
          "136",
          "--estimate",
          "--workers",
          "2",
          "-f",
          "json",
          "-q",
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

    expect(proc.exitCode).toBe(0);
    expect(proc.stderr).toBe("");
    const parsed = parseRenderJsonOutput(proc.stdout);
    expect(parsed.outputPath).toBe(join(dir, "rendered.mp4"));
    expect(parsed.srtPath).toBe(join(dir, "rendered.srt"));
    expect(parsed.workers).toBe(2);
    assertFaststartMoovBeforeMdat(parsed.outputPath);
    const probe = await probeMp4(parsed.outputPath);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.nbReadFrames).toBe(parsed.totalFrames);
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorRange).toBe("tv");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    // Scenario 6 parity on `f10 video render`: default has 0 warnings on unused named nodes;
    // `--warn-unreferenced-targets` increments warningCount cleanly.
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
        "--width",
        "240",
        "--height",
        "136",
        "--estimate",
        "--workers",
        "1",
        "-f",
        "json",
        "-q",
      ],
      { cwd: dir },
    );
    expect(defaultRenderRes.exitCode, defaultRenderRes.stderr).toBe(0);
    expect(parseRenderJsonOutput(defaultRenderRes.stdout).warningCount).toBe(parsed.warningCount);

    const optInRenderRes = await captureCli(
      [
        "video",
        "render",
        "slides-unused.json",
        "story.json",
        "-o",
        "unused-warn.mp4",
        "--draft",
        "--width",
        "240",
        "--height",
        "136",
        "--estimate",
        "--warn-unreferenced-targets",
        "--workers",
        "1",
        "-f",
        "json",
        "-q",
      ],
      { cwd: dir },
    );
    expect(optInRenderRes.exitCode, optInRenderRes.stderr).toBe(0);
    expect(parseRenderJsonOutput(optInRenderRes.stdout).warningCount).toBe(parsed.warningCount + 1);
  }, 30_000);

  it("Scenario 11: executes multi-scene .ts fixture via dist/node/bin.js (video check + video render --estimate --draft --srt --vtt) with target.*, all surviving actions, slot captions, pronunciations + say, transitions, +faststart, and BT.709/CFR/AAC parity", async () => {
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
  voice: { provider: "gemini", voiceId: "Kore" },
  pronunciations: {
    FY26E: "fiscal year twenty-six estimate",
    ARR: "annual recurring revenue",
    YoY: "year over year",
    NRR: "net revenue retention",
  },
  scenes: [
    scene({
      pageId: "revenue",
      transition: { type: "fade", durationSec: 0.35 },
      beats: [
        beat({
          id: "rev-intro",
          caption: "FY26E ARR climbed 28% YoY to $420M.",
          actions: [
            { effect: "reveal", target: target.node("rev-title") },
            { effect: "draw", target: target.node("rev-rule") },
            { effect: "revealChart", target: target.node("rev-chart") },
          ],
        }),
        beat({
          id: "rev-focus",
          caption: "FY26E adds $92M ARR (+28% YoY) on enterprise deals.",
          say: "Fiscal year twenty-six adds ninety-two million dollars in annual recurring revenue from enterprise deals.",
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

    const envNoKeys: Record<string, string | undefined> = { ...process.env };
    delete envNoKeys.GEMINI_API_KEY;
    delete envNoKeys.ELEVENLABS_API_KEY;
    delete envNoKeys.OPENAI_API_KEY;

    const runBin = (argv: readonly string[]): Promise<CaptureResult> =>
      new Promise<CaptureResult>((resolveRun, rejectRun) => {
        const child = spawn(process.execPath, [DIST_BIN_PATH, ...argv], {
          cwd: dir,
          env: envNoKeys,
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

    // 1. f10 video check --estimate via built dist/node/bin.js
    const checkProc = await runBin([
      "video",
      "check",
      "slides.ts",
      "storyboard.ts",
      "--estimate",
      "-f",
      "json",
    ]);
    expect(checkProc.exitCode, checkProc.stderr).toBe(0);
    expect(checkProc.stderr).toBe("");
    const checkJson = parseJsonOutput(checkProc.stdout);
    expect(checkJson.hasErrors).toBe(false);
    expect(checkJson.durationSource).toBe("estimate");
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

    // Pronunciations expanded into spokenText while keeping compact captionText
    const revIntro = checkJson.video.scenes[0]?.beats[0];
    expect(revIntro?.captionText).toContain("FY26E ARR");
    expect(revIntro?.spokenText).toContain("fiscal year twenty-six estimate");
    expect(revIntro?.spokenText).toContain("annual recurring revenue");
    expect(revIntro?.spokenText).toContain("year over year");
    const opsIntro = checkJson.video.scenes[1]?.beats[0];
    expect(opsIntro?.captionText).toContain("NRR");
    expect(opsIntro?.spokenText).toContain("net revenue retention");
    // Verbatim `say` override skips pronunciations
    const revFocus = checkJson.video.scenes[0]?.beats[1];
    expect(revFocus?.captionText).toBe("FY26E adds $92M ARR (+28% YoY) on enterprise deals.");
    expect(revFocus?.spokenText).toBe(
      "Fiscal year twenty-six adds ninety-two million dollars in annual recurring revenue from enterprise deals.",
    );

    // 2. f10 video render --estimate --draft --srt --vtt via built dist/node/bin.js
    const renderProc = await runBin([
      "video",
      "render",
      "slides.ts",
      "storyboard.ts",
      "--estimate",
      "--draft",
      "-o",
      "out/briefing.mp4",
      "--srt",
      "out/briefing.srt",
      "--vtt",
      "out/briefing.vtt",
      "-f",
      "json",
      "-q",
    ]);
    expect(renderProc.exitCode, renderProc.stderr).toBe(0);
    expect(renderProc.stderr).toBe("");
    const renderJson = parseRenderJsonOutput(renderProc.stdout);
    expect(renderJson.quality).toBe("draft");
    expect(renderJson.video).toEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(renderJson.warningCount).toBe(0);
    expect(renderJson.durationSource).toBe("estimate");
    expect(renderJson.captionCueCount).toBe(5);
    expect(renderJson.totalFrames).toBeGreaterThan(0);

    assertFaststartMoovBeforeMdat(renderJson.outputPath);
    const probe = await probeMp4(renderJson.outputPath);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.avgFrameRate).toBe("15/1");
    expect(probe.video.nbReadFrames).toBe(renderJson.totalFrames);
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

  it("derives page-aspect default canvas dimensions on US Letter, 4:5, A4, extreme ratios, and supports explicit CLI overrides", async () => {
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
        expectedDraft: { widthPx: 720, heightPx: 932, fps: 15 },
      },
      {
        name: "portrait4x5",
        size: { width: 540, height: 675 },
        expectedFinal: { widthPx: 1080, heightPx: 1350, fps: 30 },
        expectedDraft: { widthPx: 720, heightPx: 900, fps: 15 },
      },
      {
        name: "a4",
        size: { width: 595.28, height: 841.89 },
        expectedFinal: { widthPx: 1080, heightPx: 1528, fps: 30 },
        expectedDraft: { widthPx: 720, heightPx: 1018, fps: 15 },
      },
      {
        name: "extreme",
        size: { width: 100, height: 2500 },
        expectedFinal: { widthPx: 654, heightPx: 16384, fps: 30 },
        expectedDraft: { widthPx: 654, heightPx: 16384, fps: 15 },
      },
    ] as const;

    for (const c of cases) {
      const slidesPath = join(dir, `${c.name}.json`);
      writeFileSync(slidesPath, JSON.stringify(makeCleanSlides({ pageSize: c.size })), "utf8");

      const checkRes = await captureCli(
        ["video", "check", slidesPath, sbPath, "--estimate", "-f", "json"],
        { cwd: dir },
      );
      expect(checkRes.exitCode, c.name).toBe(0);
      expect(parseJsonOutput(checkRes.stdout).video.video).toEqual(c.expectedFinal);
    }

    // Partial --width override preserves derived height & fps; explicit --preset overrides aspect ratio
    const letterPath = join(dir, "letter.json");
    const partialOverride = await captureCli(
      ["video", "check", letterPath, sbPath, "--estimate", "--width", "900", "-f", "json"],
      { cwd: dir },
    );
    expect(partialOverride.exitCode).toBe(0);
    expect(parseJsonOutput(partialOverride.stdout).video.video).toEqual({
      widthPx: 900,
      heightPx: 1398,
      fps: 30,
    });

    const explicitPreset = await captureCli(
      ["video", "check", letterPath, sbPath, "--estimate", "--preset", "720pDraft", "-f", "json"],
      { cwd: dir },
    );
    expect(explicitPreset.exitCode).toBe(0);
    expect(parseJsonOutput(explicitPreset.stdout).video.video).toEqual({
      widthPx: 1280,
      heightPx: 720,
      fps: 15,
    });

    // End-to-end draft render on US Letter -> 720x932 @ 15fps MP4 without --preset
    const letterMp4 = join(dir, "letter-draft.mp4");
    const renderLetter = await captureCli(
      [
        "video",
        "render",
        letterPath,
        sbPath,
        "--draft",
        "--estimate",
        "-o",
        letterMp4,
        "-f",
        "json",
        "-q",
      ],
      { cwd: dir },
    );
    expect(renderLetter.exitCode, renderLetter.stderr).toBe(0);
    const letterJson = parseRenderJsonOutput(renderLetter.stdout);
    expect(letterJson.video).toEqual({ widthPx: 720, heightPx: 932, fps: 15 });
    const letterProbe = await probeMp4(letterMp4);
    expect(letterProbe.video.width).toBe(720);
    expect(letterProbe.video.height).toBe(932);
    expect(letterProbe.video.rFrameRate).toBe("15/1");
  }, 60_000);

  it("parses and executes CLI music flags (signed negative dB, --no-music conflicts, cwd resolution, JSON/text output) on check and render (Scenario 5)", async () => {
    // Help surfaces expose all 8 music flags
    for (const topic of ["video-check", "video-render"] as const) {
      const help = formatHelp(topic);
      for (const flag of [
        "--music <path>",
        "--no-music",
        "--music-volume <db>",
        "default: -6)",
        "--music-duck <db>",
        "default: -8)",
        "--music-fade-in <sec>",
        "--music-fade-out <sec>",
        "--music-offset <sec>",
        "--no-music-loop",
      ]) {
        expect(help, `${topic} missing ${flag}`).toContain(flag);
      }
    }

    // Both `--music-volume -18` and `--music-volume=-18` parse identically on check & render
    const parsedCheck = parseCliArgs([
      "video",
      "check",
      "slides.json",
      "sb.json",
      "--music",
      "bed.mp3",
      "--music-volume",
      "-18",
      "--music-duck",
      "-12.5",
      "--music-fade-in",
      "0.3",
      "--music-fade-out",
      "1.0",
      "--music-offset",
      "0.5",
      "--no-music-loop",
    ]);
    expect(parsedCheck).toMatchObject({
      kind: "video-check",
      music: {
        file: "bed.mp3",
        volumeDb: -18,
        duckDb: -12.5,
        fadeInSec: 0.3,
        fadeOutSec: 1,
        startOffsetSec: 0.5,
        loop: false,
      },
    });

    const parsedRenderEq = parseCliArgs([
      "video",
      "render",
      "slides.json",
      "sb.json",
      "-o",
      "out.mp4",
      "--music=bed.wav",
      "--music-volume=-18",
      "--music-duck=-12",
    ]);
    expect(parsedRenderEq).toMatchObject({
      kind: "video-render",
      music: { file: "bed.wav", volumeDb: -18, duckDb: -12 },
    });

    const parsedNoMusic = parseCliArgs(["video", "check", "slides.json", "sb.json", "--no-music"]);
    expect(parsedNoMusic).toMatchObject({ kind: "video-check", music: false });

    // Invalid music flag usages -> CliUsageError (exit 2)
    const dir = makeTempDir("f10-cli-music-");
    const badMusicInvocations: readonly (readonly string[])[] = [
      ["video", "check", "s.json", "b.json", "--no-music", "--music", "a.mp3"],
      ["video", "check", "s.json", "b.json", "--no-music", "--music-volume", "-16"],
      ["video", "check", "s.json", "b.json", "--no-music", "--music-duck", "-8"],
      ["video", "check", "s.json", "b.json", "--no-music", "--music-fade-in", "0.5"],
      ["video", "check", "s.json", "b.json", "--no-music", "--music-fade-out", "1"],
      ["video", "check", "s.json", "b.json", "--no-music", "--music-offset", "0.2"],
      ["video", "check", "s.json", "b.json", "--no-music", "--no-music-loop"],
      ["video", "render", "s.json", "b.json", "-o", "o.mp4", "--no-music", "--music", "a.mp3"],
      ["video", "check", "s.json", "b.json", "--music", "   "],
      ["video", "check", "s.json", "b.json", "--music", "-"],
      ["video", "check", "s.json", "b.json", "--music", "--music-volume", "-18"],
      ["video", "check", "s.json", "b.json", "--music-volume"],
      ["video", "check", "s.json", "b.json", "--music-volume", "-61"],
      ["video", "check", "s.json", "b.json", "--music-volume", "13"],
      ["video", "check", "s.json", "b.json", "--music-volume", "1e1"],
      ["video", "check", "s.json", "b.json", "--music-duck", "1"],
      ["video", "check", "s.json", "b.json", "--music-duck", "-49"],
      ["video", "check", "s.json", "b.json", "--music-fade-in", "-0.5"],
      ["video", "check", "s.json", "b.json", "--music-fade-out", "-1"],
      ["video", "check", "s.json", "b.json", "--music-offset", "-2"],
    ];
    for (const argv of badMusicInvocations) {
      expect(() => parseCliArgs(argv), argv.join(" ")).toThrowError(CliUsageError);
      const res = await captureCli(argv, { cwd: dir });
      expect(res.exitCode, argv.join(" ")).toBe(2);
      expect(res.stderr).toMatch(/^error: /);
    }

    // End-to-end path resolution: --music resolves from cwd, storyboard.music.file resolves from storyboard dir
    const subDir = join(dir, "deck");
    mkdirSync(subDir, { recursive: true });
    const slidesPath = join(subDir, "slides.json");
    const sbSubPath = join(subDir, "sb.json");
    const sbMissingMusicPath = join(subDir, "sb-missing-music.json");
    const cwdMusicPath = join(dir, "cwd-bed.wav");
    const sbMusicPath = join(subDir, "sb-bed.wav");

    writeFileSync(slidesPath, JSON.stringify(makeCleanSlides()), "utf8");
    writeFileSync(cwdMusicPath, makeToneWav(48_000, 1.5), undefined);
    writeFileSync(sbMusicPath, makeToneWav(48_000, 1.5), undefined);

    writeFileSync(sbSubPath, JSON.stringify(makeCliMusicStoryboard("sb-bed.wav")), "utf8");
    writeFileSync(
      sbMissingMusicPath,
      JSON.stringify(makeCliMusicStoryboard("missing-bed.mp3")),
      "utf8",
    );

    // 1. Storyboard-relative music resolves from storyboard dir cleanly (FFmpeg-free)
    const chkSbMusic = await captureCli(
      ["video", "check", "deck/slides.json", "deck/sb.json", "--estimate", "-f", "json"],
      { cwd: dir },
    );
    expect(chkSbMusic.exitCode, chkSbMusic.stderr).toBe(0);
    expect(parseJsonOutput(chkSbMusic.stdout).musicPath).toBe(sbMusicPath);

    // 2. CLI --music resolves from cwd, overriding storyboard.music
    const chkCwdMusic = await captureCli(
      [
        "video",
        "check",
        "deck/slides.json",
        "deck/sb.json",
        "--estimate",
        "--music",
        "cwd-bed.wav",
        "--music-volume",
        "-18",
        "--music-duck",
        "-12",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(chkCwdMusic.exitCode, chkCwdMusic.stderr).toBe(0);
    expect(parseJsonOutput(chkCwdMusic.stdout).musicPath).toBe(cwdMusicPath);

    // 3. --no-music suppresses missing storyboard music and omits musicPath
    const chkDisabled = await captureCli(
      [
        "video",
        "check",
        "deck/slides.json",
        "deck/sb-missing-music.json",
        "--estimate",
        "--no-music",
        "-f",
        "json",
      ],
      { cwd: dir },
    );
    expect(chkDisabled.exitCode, chkDisabled.stderr).toBe(0);
    expect(Object.hasOwn(parseJsonOutput(chkDisabled.stdout), "musicPath")).toBe(false);

    // 4. Missing storyboard music without --no-music exits 2 with AUDIO_FILE_NOT_FOUND
    const chkMissing = await captureCli(
      ["video", "check", "deck/slides.json", "deck/sb-missing-music.json", "--estimate"],
      { cwd: dir },
    );
    expect(chkMissing.exitCode).toBe(2);
    expect(chkMissing.stderr).toContain("AUDIO_FILE_NOT_FOUND");

    // 5. Render text output appends `| music=<basename>`, JSON emits `musicPath`, and without music omits it
    const outTextMp4 = join(dir, "render-music-text.mp4");
    const renderText = await captureCli(
      [
        "video",
        "render",
        "deck/slides.json",
        "deck/sb.json",
        "--draft",
        "--estimate",
        "--width",
        "320",
        "--height",
        "180",
        "--workers",
        "1",
        "--music",
        "cwd-bed.wav",
        "--music-volume",
        "-18",
        "--music-duck",
        "-12",
        "--music-fade-in",
        "0.2",
        "--music-fade-out",
        "0.3",
        "--music-offset",
        "0.1",
        "--no-music-loop",
        "-o",
        outTextMp4,
        "-q",
      ],
      { cwd: dir },
    );
    expect(renderText.exitCode, renderText.stderr).toBe(0);
    expect(renderText.stdout).toMatch(/Audio: .* \| music=cwd-bed\.wav\n/);

    const outJsonMp4 = join(dir, "render-music-json.mp4");
    const renderJson = await captureCli(
      [
        "video",
        "render",
        "deck/slides.json",
        "deck/sb.json",
        "--draft",
        "--estimate",
        "--width",
        "320",
        "--height",
        "180",
        "--workers",
        "1",
        "--music",
        "cwd-bed.wav",
        "--music-volume=-18",
        "-o",
        outJsonMp4,
        "-f",
        "json",
        "-q",
      ],
      { cwd: dir },
    );
    expect(renderJson.exitCode, renderJson.stderr).toBe(0);
    const parsedRender = parseRenderJsonOutput(renderJson.stdout);
    expect(parsedRender.musicPath).toBe(cwdMusicPath);
    expect(["linear", "dynamic"]).toContain(parsedRender.loudness.normalizationType);

    const outMutedMp4 = join(dir, "render-no-music.mp4");
    const renderMuted = await captureCli(
      [
        "video",
        "render",
        "deck/slides.json",
        "deck/sb-missing-music.json",
        "--draft",
        "--estimate",
        "--width",
        "320",
        "--height",
        "180",
        "--workers",
        "1",
        "--no-music",
        "-o",
        outMutedMp4,
        "-q",
      ],
      { cwd: dir },
    );
    expect(renderMuted.exitCode, renderMuted.stderr).toBe(0);
    expect(renderMuted.stdout).not.toContain("music=");
  }, 60_000);
});
