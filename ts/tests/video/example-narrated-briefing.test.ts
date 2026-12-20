import { spawn } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import type { DocumentSpec } from "../../src/index.js";
import type {
  CheckJsonOutput,
  CliIo,
  VideoCheckJsonOutput,
  VideoRenderJsonOutput,
} from "../../src/node/cli/index.js";
import { runCli } from "../../src/node/cli/index.js";
import { compile } from "../../src/node/index.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";
import { parseZip } from "../helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const EXAMPLE_DIR = resolve(REPO_ROOT, "examples/narrated-briefing");
const SLIDES_PATH = resolve(EXAMPLE_DIR, "slides.ts");
const STORYBOARD_PATH = resolve(EXAMPLE_DIR, "storyboard.ts");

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

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isCheckJsonOutput(value: unknown): value is CheckJsonOutput {
  return isRecord(value) && isRecord(value.summary) && Array.isArray(value.diagnostics);
}

function parseCheckJson(raw: string): CheckJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isCheckJsonOutput(parsed)) {
    throw new Error("expected CheckJsonOutput with summary and diagnostics");
  }
  return parsed;
}

function isVideoCheckJsonOutput(value: unknown): value is VideoCheckJsonOutput {
  return (
    isRecord(value) &&
    typeof value.hasErrors === "boolean" &&
    (value.durationSource === "audio" || value.durationSource === "estimate") &&
    isRecord(value.spatial) &&
    isRecord(value.video)
  );
}

function parseVideoCheckJson(raw: string): VideoCheckJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isVideoCheckJsonOutput(parsed)) {
    throw new Error("expected VideoCheckJsonOutput");
  }
  return parsed;
}

function isVideoRenderJsonOutput(value: unknown): value is VideoRenderJsonOutput {
  return (
    isRecord(value) &&
    typeof value.outputPath === "string" &&
    typeof value.byteLength === "number" &&
    (value.quality === "final" || value.quality === "draft") &&
    isRecord(value.video) &&
    isRecord(value.loudness)
  );
}

function parseVideoRenderJson(raw: string): VideoRenderJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isVideoRenderJsonOutput(parsed)) {
    throw new Error("expected VideoRenderJsonOutput");
  }
  return parsed;
}

function isDocumentSpec(value: unknown): value is DocumentSpec {
  return (
    isRecord(value) &&
    isRecord(value.defaultPageSize) &&
    isRecord(value.themes) &&
    typeof value.defaultTheme === "string" &&
    Array.isArray(value.pages)
  );
}

function envWithoutTtsKeys(): Readonly<Record<string, string | undefined>> {
  const env: Record<string, string | undefined> = { ...process.env };
  delete env.GEMINI_API_KEY;
  delete env.ELEVENLABS_API_KEY;
  delete env.OPENAI_API_KEY;
  return env;
}

async function captureCli(argv: readonly string[]): Promise<{
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}> {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    cwd: REPO_ROOT,
    env: envWithoutTtsKeys(),
    fetch: () => Promise.reject(new Error("unexpected network fetch during offline test")),
    readStdin: () => Promise.resolve(""),
    writeStdout: (chunk: string) => {
      stdout += chunk;
    },
    writeStdoutBytes: () => undefined,
    writeStderr: (chunk: string) => {
      stderr += chunk;
    },
  };
  const exitCode = await runCli(argv, io);
  return { exitCode, stdout, stderr };
}

function spawnBin(argv: readonly string[]): Promise<{
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}> {
  return new Promise((resolveRun, rejectRun) => {
    const child = spawn(process.execPath, [DIST_BIN_PATH, ...argv], {
      cwd: REPO_ROOT,
      env: envWithoutTtsKeys(),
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

describe("Example: examples/narrated-briefing/ end-to-end showcase", () => {
  it("contains only source text files with zero committed binary media artifacts", () => {
    const entries = readdirSync(EXAMPLE_DIR)
      .filter((name) => name !== "out" && name !== ".f10-cache")
      .toSorted();
    expect(entries).toStrictEqual(["README.md", "slides.ts", "storyboard.ts", "tsconfig.json"]);
  });

  it("Scenario 1: passes spatial audit with 0 errors/0 warnings and emits valid PDF and PPTX from slides.ts", async () => {
    const checkRun = await captureCli([
      "check",
      "examples/narrated-briefing/slides.ts",
      "-f",
      "json",
    ]);
    expect(checkRun.exitCode, checkRun.stderr).toBe(0);
    expect(checkRun.stderr).toBe("");

    const parsed = parseCheckJson(checkRun.stdout);
    expect(parsed.summary.pageCount).toBe(4);
    expect(parsed.summary.errorCount).toBe(0);
    expect(parsed.summary.warningCount).toBe(0);
    expect(parsed.summary.canEmitPdf).toBe(true);
    expect(parsed.diagnostics).toStrictEqual([]);

    const mod: unknown = await import(pathToFileURL(SLIDES_PATH).href);
    expect(isRecord(mod) && isDocumentSpec(mod.default)).toBe(true);
    if (!isRecord(mod) || !isDocumentSpec(mod.default)) {
      return;
    }

    using compiled = compile(mod.default);
    expect(compiled.hasErrors()).toBe(false);
    expect(compiled.diagnostics()).toStrictEqual([]);

    const pdfBytes = compiled.emitPdf();
    expect(pdfBytes.byteLength).toBeGreaterThan(1024);
    expect(new TextDecoder("ascii").decode(pdfBytes.subarray(0, 8))).toBe("%PDF-1.7");

    const pptxBytes = compiled.emitPptx();
    expect(pptxBytes.byteLength).toBeGreaterThan(1024);
    const zip = parseZip(pptxBytes);
    const entryNames = zip.entryNames();
    expect(entryNames).toContain("ppt/slides/slide1.xml");
    expect(entryNames).toContain("ppt/slides/slide2.xml");
    expect(entryNames).toContain("ppt/slides/slide3.xml");
    expect(entryNames).toContain("ppt/slides/slide4.xml");
  });

  it("Scenario 2: passes offline f10 video check --estimate with 0 errors/0 warnings, 0 unreferenced targets, and pronunciation + say expansion", async () => {
    const run = await captureCli([
      "video",
      "check",
      SLIDES_PATH,
      STORYBOARD_PATH,
      "--estimate",
      "-f",
      "json",
    ]);
    expect(run.exitCode, run.stderr).toBe(0);
    expect(run.stderr).toBe("");

    const report = parseVideoCheckJson(run.stdout);
    expect(report.hasErrors).toBe(false);
    expect(report.durationSource).toBe("estimate");
    expect(report.spatial.summary.errorCount).toBe(0);
    expect(report.spatial.summary.warningCount).toBe(0);
    expect(report.video.errorCount).toBe(0);
    expect(report.video.warningCount).toBe(0);
    expect(report.video.unreferencedTargets).toStrictEqual([]);

    expect(report.video.scenes).toHaveLength(4);
    expect(report.video.scenes.map((s) => s.pageId)).toStrictEqual([
      "hero-overview",
      "revenue-trajectory",
      "unit-economics",
      "platform-flow",
    ]);
    for (const scene of report.video.scenes) {
      expect(scene.captionMode).toBe("slot");
      expect(scene.captionTarget).toBe("caption-slot");
    }
    expect(report.video.scenes[0]?.transition).toEqual({ type: "fade" });
    expect(report.video.scenes[1]?.transition).toEqual({ type: "slide", direction: "left" });
    expect(report.video.scenes[2]?.transition).toEqual({ type: "fade" });
    expect(report.video.scenes[3]?.transition).toEqual({ type: "cut" });

    // Verify pronunciations expand into spokenText while keeping compact captionText
    const heroIntro = report.video.scenes[0]?.beats[0];
    expect(heroIntro?.captionText).toContain("FY26E ARR");
    expect(heroIntro?.spokenText).toContain("fiscal year twenty-six estimate");
    expect(heroIntro?.spokenText).toContain("annual recurring revenue");

    const heroKpis = report.video.scenes[0]?.beats[1];
    expect(heroKpis?.captionText).toContain("YoY");
    expect(heroKpis?.captionText).toContain("NRR");
    expect(heroKpis?.spokenText).toContain("year over year");
    expect(heroKpis?.spokenText).toContain("net revenue retention");

    const heroMargin = report.video.scenes[0]?.beats[2];
    expect(heroMargin?.captionText).toContain("bps");
    expect(heroMargin?.spokenText).toContain("basis points");

    const revCagr = report.video.scenes[1]?.beats[1];
    expect(revCagr?.captionText).toContain("CAGR");
    expect(revCagr?.spokenText).toContain("compound annual growth rate");

    // Verify explicit `say` override separates natural spoken prose from compact caption notation
    const revFocus = report.video.scenes[1]?.beats[2];
    expect(revFocus?.captionText).toBe("FY26E adds $92M ARR (+28% YoY) on enterprise deals.");
    expect(revFocus?.spokenText).toBe(
      "Fiscal year twenty-six adds ninety-two million dollars in annual recurring revenue from enterprise deals.",
    );
  });

  it("Scenario 3: renders a faststart BT.709 H.264/AAC CFR draft MP4 with valid .srt and .vtt sidecars offline", async () => {
    const outDir = makeTempDir("f10-narrated-briefing-render-");
    const mp4Path = join(outDir, "briefing.mp4");
    const srtPath = join(outDir, "briefing.srt");
    const vttPath = join(outDir, "briefing.vtt");

    const run = await spawnBin([
      "video",
      "render",
      "examples/narrated-briefing/slides.ts",
      "examples/narrated-briefing/storyboard.ts",
      "--estimate",
      "--draft",
      "-o",
      mp4Path,
      "--srt",
      srtPath,
      "--vtt",
      vttPath,
      "-f",
      "json",
      "-q",
    ]);

    expect(run.exitCode, run.stderr).toBe(0);
    expect(run.stderr).toBe("");

    const summary = parseVideoRenderJson(run.stdout);
    expect(summary.quality).toBe("draft");
    expect(summary.video).toStrictEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(summary.warningCount).toBe(0);
    expect(summary.durationSource).toBe("estimate");
    expect(summary.loudness.normalizationType).toBe("silent");
    expect(summary.captionCueCount).toBe(12);
    expect(summary.totalFrames).toBeGreaterThan(0);

    // ISO BMFF +faststart check (moov precedes mdat)
    assertFaststartMoovBeforeMdat(mp4Path);

    // ffprobe stream, CFR, BT.709 color tag, and stereo AAC checks
    const probed = await probeMp4(mp4Path);
    expect(probed.video.codecName).toBe("h264");
    expect(probed.video.pixFmt).toBe("yuv420p");
    expect(probed.video.width).toBe(1280);
    expect(probed.video.height).toBe(720);
    expect(probed.video.rFrameRate).toBe("15/1");
    expect(probed.video.avgFrameRate).toBe("15/1");
    expect(probed.video.nbReadFrames).toBe(summary.totalFrames);
    expect(probed.video.colorPrimaries).toBe("bt709");
    expect(probed.video.colorTransfer).toBe("bt709");
    expect(probed.video.colorSpace).toBe("bt709");
    expect(probed.video.colorRange).toBe("tv");

    expect(probed.audio.codecName).toBe("aac");
    expect(probed.audio.sampleRate).toBe(48_000);
    expect(probed.audio.channels).toBe(2);

    // Sidecar .srt and .vtt verification
    const srtText = readFileSync(srtPath, "utf8");
    const vttText = readFileSync(vttPath, "utf8");
    expect(vttText.startsWith("WEBVTT\n\n")).toBe(true);

    const srtArrows = srtText.match(/-->/g) ?? [];
    const vttArrows = vttText.match(/-->/g) ?? [];
    expect(srtArrows).toHaveLength(summary.captionCueCount);
    expect(vttArrows).toHaveLength(summary.captionCueCount);
    expect(srtText).toContain("1\n00:00:00,000 -->");
    expect(srtText).toContain("FY26E adds $92M ARR (+28% YoY) on\nenterprise deals.");
    expect(vttText).toContain("hero-intro\n00:00:00.000 -->");
    expect(vttText).toContain("FY26E adds $92M ARR (+28% YoY) on\nenterprise deals.");
  }, 60_000);
});
