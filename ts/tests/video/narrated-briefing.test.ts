import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { isBuiltDocument } from "../../src/index.js";
import type { DocumentSpec } from "../../src/index.js";
import type { VideoCheckJsonOutput, VideoRenderJsonOutput } from "../../src/node/cli/index.js";
import { loadDocumentInput, loadStoryboardInput } from "../../src/node/cli/input.js";
import { compile } from "../../src/node/index.js";
import { VIDEO_PRESETS, checkVideo, formatSrt, formatVtt } from "../../src/node/video/index.js";
import type { StoryboardSpec } from "../../src/node/video/index.js";
import { solveVideoTimeline } from "../../src/video/timeline.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "../helpers/mp4.js";
import { parseZip } from "../helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const EXAMPLE_DIR = resolve(REPO_ROOT, "examples/narrated-briefing");
const SLIDES_PATH = resolve(EXAMPLE_DIR, "slides.ts");
const STORYBOARD_PATH = resolve(EXAMPLE_DIR, "storyboard.ts");

const EXPECTED_PAGE_IDS = [
  "revenue-mix",
  "ebitda-bridge",
  "platform-architecture",
  "capital-outlook",
] as const;

const EXPECTED_EFFECTS = [
  "reveal",
  "revealRows",
  "revealChart",
  "draw",
  "highlight",
  "emphasisBox",
  "zoom",
] as const;

const EXPECTED_CHART_PRESETS = ["stackedArea", "varianceBridge", "donut"] as const;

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

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isDocumentSpec(value: unknown): value is DocumentSpec {
  if (!isPlainObject(value)) {
    return false;
  }
  return (
    typeof Reflect.get(value, "defaultTheme") === "string" &&
    isPlainObject(Reflect.get(value, "defaultPageSize")) &&
    isPlainObject(Reflect.get(value, "themes")) &&
    Array.isArray(Reflect.get(value, "pages"))
  );
}

async function loadExampleInputs(): Promise<{
  readonly slides: DocumentSpec;
  readonly storyboard: StoryboardSpec;
}> {
  const io = {
    cwd: REPO_ROOT,
    readStdin: () => Promise.resolve(""),
  };
  const loadedSlides = await loadDocumentInput(SLIDES_PATH, undefined, io);
  if (isBuiltDocument(loadedSlides.document) || !isDocumentSpec(loadedSlides.document)) {
    throw new Error("expected examples/narrated-briefing/slides.ts to export a raw DocumentSpec");
  }
  const loadedStoryboard = await loadStoryboardInput(STORYBOARD_PATH, undefined, io);
  return {
    slides: loadedSlides.document,
    storyboard: loadedStoryboard.storyboard,
  };
}

interface SpawnResult {
  readonly exitCode: number;
  readonly stdout: string;
  readonly stderr: string;
}

function runBuiltBin(
  args: readonly string[],
  env: Readonly<Record<string, string | undefined>>,
): Promise<SpawnResult> {
  return new Promise<SpawnResult>((resolveRun, rejectRun) => {
    const child = spawn(process.execPath, [DIST_BIN_PATH, ...args], {
      cwd: REPO_ROOT,
      env,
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

function envWithoutTtsKeys(): Readonly<Record<string, string | undefined>> {
  const filtered: Record<string, string | undefined> = {};
  for (const [key, value] of Object.entries(process.env)) {
    if (key === "GEMINI_API_KEY" || key === "OPENAI_API_KEY" || key === "ELEVENLABS_API_KEY") {
      continue;
    }
    filtered[key] = value;
  }
  return filtered;
}

function isVideoCheckJsonOutput(value: unknown): value is VideoCheckJsonOutput {
  if (!isPlainObject(value)) {
    return false;
  }
  const durationSource: unknown = Reflect.get(value, "durationSource");
  return (
    typeof Reflect.get(value, "hasErrors") === "boolean" &&
    (durationSource === "audio" || durationSource === "estimate") &&
    isPlainObject(Reflect.get(value, "spatial")) &&
    isPlainObject(Reflect.get(value, "video"))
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
  if (!isPlainObject(value)) {
    return false;
  }
  const quality: unknown = Reflect.get(value, "quality");
  return (
    typeof Reflect.get(value, "outputPath") === "string" &&
    typeof Reflect.get(value, "byteLength") === "number" &&
    typeof Reflect.get(value, "totalFrames") === "number" &&
    typeof Reflect.get(value, "warningCount") === "number" &&
    (quality === "final" || quality === "draft")
  );
}

function parseVideoRenderJson(raw: string): VideoRenderJsonOutput {
  const parsed: unknown = JSON.parse(raw);
  if (!isVideoRenderJsonOutput(parsed)) {
    throw new Error("expected VideoRenderJsonOutput");
  }
  return parsed;
}

function extractImportSpecifiers(source: string): readonly string[] {
  const out: string[] = [];
  for (const match of source.matchAll(/\bfrom\s+["']([^"']+)["']/g)) {
    if (match[1] !== undefined) {
      out.push(match[1]);
    }
  }
  return out;
}

function extractCueBodies(sidecarText: string, format: "srt" | "vtt"): readonly string[] {
  const body = format === "vtt" ? sidecarText.replace(/^WEBVTT\n\n/, "") : sidecarText;
  const blocks = body
    .trim()
    .split("\n\n")
    .filter((block) => block.length > 0);
  return blocks.map((block) => {
    const lines = block.split("\n");
    const timingIdx = lines.findIndex((line) => line.includes("-->"));
    expect(timingIdx, `${format} cue block missing timing line: ${block}`).toBeGreaterThanOrEqual(
      0,
    );
    return lines.slice(timingIdx + 1).join(" ");
  });
}

function escapeExpectedVtt(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function assertSidecarCuesMatchStoryboard(
  srtText: string,
  vttText: string,
  storyboard: StoryboardSpec,
): void {
  const expectedCaptions = storyboard.scenes.flatMap((sc) =>
    sc.beats.map((b) => {
      if (b.caption === undefined) {
        throw new Error(`expected beat "${b.id ?? "(unnamed)"}" to define caption`);
      }
      return b.caption;
    }),
  );
  expect(expectedCaptions).toHaveLength(11);

  expect(vttText.startsWith("WEBVTT\n\n")).toBe(true);
  const srtBodies = extractCueBodies(srtText, "srt");
  const vttBodies = extractCueBodies(vttText, "vtt");

  expect(srtBodies).toEqual(expectedCaptions);
  expect(vttBodies).toEqual(expectedCaptions.map(escapeExpectedVtt));
  expect(srtText).toContain("R&D");
  expect(vttText).toContain("R&amp;D");
  expect(vttText).not.toContain("R&D");
}

describe("examples/narrated-briefing video-first showcase", () => {
  it("Scenario 1: stays self-contained and compiles cleanly to deterministic PDF and 4-slide 16:9 PPTX", async () => {
    const slidesSource = readFileSync(SLIDES_PATH, "utf8");
    const storyboardSource = readFileSync(STORYBOARD_PATH, "utf8");

    for (const [name, src] of [
      ["slides.ts", slidesSource],
      ["storyboard.ts", storyboardSource],
    ] as const) {
      expect(src, `${name} must not import f10-engine/presets/`).not.toContain(
        "f10-engine/presets/",
      );
      expect(src, `${name} must not contain parent relative imports`).not.toContain("../");
      expect(src, `${name} must not reference assetFile`).not.toContain("assetFile");
    }

    const slideImports = extractImportSpecifiers(slidesSource);
    expect(slideImports.length).toBeGreaterThan(0);
    expect(slideImports.every((spec) => spec === "f10-engine")).toBe(true);

    const storyboardImports = extractImportSpecifiers(storyboardSource);
    expect(storyboardImports.length).toBeGreaterThan(0);
    expect(storyboardImports.every((spec) => spec === "f10-engine/video")).toBe(true);

    const { slides } = await loadExampleInputs();
    using compiled = compile(slides);

    expect(compiled.diagnostics()).toEqual([]);

    const summary = compiled.summary();
    expect(summary.canEmitPdf).toBe(true);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.pages).toHaveLength(4);
    expect(summary.pages.map((p) => p.pageId)).toEqual([...EXPECTED_PAGE_IDS]);
    for (const p of summary.pages) {
      expect(p.size).toEqual({ width: 960, height: 540 });
      expect(p.errorCount).toBe(0);
      expect(p.warningCount).toBe(0);
    }

    // Deterministic %PDF-1.7 emission
    const pdf1 = compiled.emitPdf();
    const pdf2 = compiled.emitPdf();
    expect(Buffer.from(pdf1.subarray(0, 8)).toString("ascii")).toBe("%PDF-1.7");
    expect(pdf1).toStrictEqual(pdf2);

    // Deterministic valid 4-slide 960x540pt OOXML archive
    const pptx1 = compiled.emitPptx();
    const pptx2 = compiled.emitPptx();
    expect(pptx1).toStrictEqual(pptx2);

    const zip = parseZip(pptx1);
    const presentationXml = zip.readText("ppt/presentation.xml");
    const expectedCx = Math.round(960 * 12_700);
    const expectedCy = Math.round(540 * 12_700);
    expect(presentationXml).toContain(`<p:sldSz cx="${expectedCx}" cy="${expectedCy}"/>`);
    expect(zip.readText("docProps/app.xml")).toContain("<Slides>4</Slides>");

    for (let idx = 1; idx <= 4; idx += 1) {
      expect(zip.entries.has(`ppt/slides/slide${idx}.xml`)).toBe(true);
    }
    expect(zip.entries.has("ppt/slides/slide5.xml")).toBe(false);

    // Native unglued diagram connectors on Slide 3
    const slide3Xml = zip.readText("ppt/slides/slide3.xml");
    expect(slide3Xml).toContain('prst="straightConnector1"');
    expect(slide3Xml).not.toMatch(/<a:(?:stCxn|endCxn)\b/);
  }, 30_000);

  it("Scenario 2: passes programmatic checkVideo() and satisfies pronunciation, camera zoom, page-level spotlight, and release invariants", async () => {
    const { slides, storyboard } = await loadExampleInputs();
    using compiled = compile(slides);

    const result = await checkVideo(compiled, storyboard, { estimate: true });
    expect(result.hasErrors).toBe(false);
    expect(result.durationSource).toBe("estimate");
    expect(result.spatialDiagnostics).toEqual([]);
    expect(result.videoReport.errorCount).toBe(0);
    expect(result.videoReport.warningCount).toBe(0);
    expect(result.videoReport.unreferencedTargets).toEqual([]);
    expect(Object.hasOwn(result, "captionReport")).toBe(false);

    const cues = result.captionCues;
    expect(cues).toBeDefined();
    if (cues === undefined) {
      return;
    }
    expect(cues).toHaveLength(11);

    const srt = formatSrt(cues);
    const vtt = formatVtt(cues);
    assertSidecarCuesMatchStoryboard(srt, vtt, storyboard);

    // Coverage of all 7 motion actions
    const seenEffects = new Set(
      storyboard.scenes.flatMap((sc) =>
        sc.beats.flatMap((b) => (b.actions ?? []).map((a) => a.effect)),
      ),
    );
    for (const effect of EXPECTED_EFFECTS) {
      expect(seenEffects.has(effect), `missing action effect "${effect}"`).toBe(true);
    }

    // Coverage of all 3 chart presets and absence of removed caption-slot nodes
    const targets = compiled.targets();
    for (const pg of targets.pages) {
      expect(pg.nodes.some((node) => node.id === "caption-slot")).toBe(false);
    }
    const seenPresets = new Set(
      targets.pages.flatMap((pg) =>
        pg.nodes.flatMap((node) => (node.detail?.type === "chart" ? [node.detail.preset] : [])),
      ),
    );
    for (const preset of EXPECTED_CHART_PRESETS) {
      expect(seenPresets.has(preset), `missing chart preset "${preset}"`).toBe(true);
    }

    // Coverage of Scene 3 native composable `diagram` (`edge` + `bus` + attached connector labels)
    const fabricDiagram = targets.pages[2]?.nodes.find((node) => node.id === "fabric-diagram");
    expect(fabricDiagram?.detail?.type).toBe("diagram");
    if (fabricDiagram?.detail?.type === "diagram") {
      expect(fabricDiagram.detail.connectors).toHaveLength(2);
      const conn0 = fabricDiagram.detail.connectors[0];
      const conn1 = fabricDiagram.detail.connectors[1];
      expect(conn0?.kind).toBe("edge");
      if (conn0?.kind === "edge") {
        expect(conn0.fromAnchor).toBe("ingress");
        expect(conn0.toAnchor).toBe("scheduler");
        expect(conn0.labels).toHaveLength(1);
      }
      expect(conn1?.kind).toBe("bus");
      if (conn1?.kind === "bus") {
        expect(conn1.fromAnchor).toBe("scheduler");
        expect(conn1.branches.map((branch) => branch.toAnchor)).toEqual(["pod-us", "pod-eu"]);
        expect(conn1.labels).toHaveLength(1);
      }
    }

    // Pronunciations expansion vs verbatim `say` escape hatch
    const revOpen = result.videoReport.scenes[0]?.beats[0];
    expect(revOpen?.beatId).toBe("rev-open");
    expect(revOpen?.captionText).toContain("FY26");
    expect(revOpen?.captionText).toContain("ARR");
    expect(revOpen?.captionText).toContain("YoY");
    expect(revOpen?.spokenText).toContain("fiscal year twenty-six");
    expect(revOpen?.spokenText).toContain("annual recurring revenue");
    expect(revOpen?.spokenText).toContain("year over year");

    const ebitdaSummary = result.videoReport.scenes[1]?.beats[2];
    const rawEbitdaSummary = storyboard.scenes[1]?.beats[2];
    expect(ebitdaSummary?.beatId).toBe("ebitda-summary");
    expect(ebitdaSummary?.captionText).toBe("FY26 EBITDA rose +65% YoY to 26.7% margin.");
    expect(rawEbitdaSummary?.say).toBeDefined();
    expect(ebitdaSummary?.spokenText).toBe(rawEbitdaSummary?.say);
    expect(ebitdaSummary?.spokenText).not.toContain("fiscal year twenty-six");
    expect(ebitdaSummary?.spokenText).not.toContain("year over year");

    // Solve CFR timeline and assert transitions, camera zoom, HUD pinning, and release invariants
    const video = VIDEO_PRESETS["1080p"];
    const tl = solveVideoTimeline({
      storyboard,
      targets,
      video,
      estimateMissingDurations: true,
    });
    expect(tl.scenes).toHaveLength(4);

    // Scene 1 emits `fade`; Scene 2 emits `slide(left)`
    const scene1 = tl.scenes[0];
    const scene2 = tl.scenes[1];
    expect(scene1).toBeDefined();
    expect(scene2).toBeDefined();
    if (scene1 !== undefined) {
      expect(scene1.transitionFrames).toBeGreaterThan(0);
      for (let f = scene1.transitionStartFrame; f < scene1.endFrame; f += 1) {
        const trUnit = tl.stateAt(f);
        expect(trUnit.type).toBe("transition");
        if (trUnit.type === "transition") {
          expect(trUnit.transition.kind).toEqual({ type: "fade" });
        }
      }
    }
    if (scene2 !== undefined) {
      expect(scene2.transitionFrames).toBeGreaterThan(0);
      for (let f = scene2.transitionStartFrame; f < scene2.endFrame; f += 1) {
        const trUnit = tl.stateAt(f);
        expect(trUnit.type).toBe("transition");
        if (trUnit.type === "transition") {
          expect(trUnit.transition.kind).toEqual({ type: "slide", direction: "left" });
        }
      }
    }

    // Scene 3: Beat 2 zoom -> continuous A -> B pan -> Beat 3 zoom -> outgoing zoomed slide transition
    const scene3 = tl.scenes[2];
    expect(scene3).toBeDefined();
    if (scene3 === undefined) {
      return;
    }
    const s3Beat2 = scene3.beats[1];
    const s3Beat3 = scene3.beats[2];
    expect(s3Beat2).toBeDefined();
    expect(s3Beat3).toBeDefined();
    if (s3Beat2 === undefined || s3Beat3 === undefined) {
      return;
    }

    // Settled Pose A (Beat 2 on panel-diagram) & Pose B (Beat 3 on metrics-card)
    const s3Beat2MidFrame = Math.floor((s3Beat2.startFrame + s3Beat2.endFrame) / 2);
    const s3Beat2Unit = tl.stateAt(s3Beat2MidFrame);
    expect(s3Beat2Unit.type).toBe("frame");
    const s3Beat3SettledFrame = Math.min(
      s3Beat3.startFrame + Math.ceil(0.7 * video.fps),
      scene3.transitionStartFrame - 1,
    );
    const s3Beat3Unit = tl.stateAt(s3Beat3SettledFrame);
    expect(s3Beat3Unit.type).toBe("frame");

    if (s3Beat2Unit.type !== "frame" || s3Beat3Unit.type !== "frame") {
      return;
    }
    const poseAWidth = s3Beat2Unit.state.camera?.rect.width;
    const poseBWidth = s3Beat3Unit.state.camera?.rect.width;
    expect(poseAWidth).toBeDefined();
    expect(poseBWidth).toBeDefined();
    if (poseAWidth === undefined || poseBWidth === undefined) {
      return;
    }
    expect(poseAWidth).toBeLessThan(960);
    expect(poseBWidth).toBeLessThan(960);
    expect(s3Beat2Unit.state.spotlight?.opacity).toBe(1);
    expect(s3Beat2Unit.state.spotlight?.cutouts).toHaveLength(1);
    expect(s3Beat3Unit.state.spotlight?.opacity).toBe(1);
    expect(s3Beat3Unit.state.spotlight?.cutouts).toHaveLength(1);
    expect(s3Beat3Unit.state.camera?.rect.x ?? 0).toBeGreaterThan(
      s3Beat2Unit.state.camera?.rect.x ?? 0,
    );

    // Exhaustive frame check across [Pose A, transitionStart): continuous A -> B pan & zero-flash spotlight
    const maxPoseWidth = Math.max(poseAWidth, poseBWidth);
    let sawCrossFadeFrame = false;
    for (let f = s3Beat2MidFrame; f < scene3.transitionStartFrame; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        expect(unit.state.camera?.rect.width).toBeLessThan(960);
        expect(unit.state.camera?.rect.width).toBeLessThanOrEqual(maxPoseWidth + 1e-6);
        expect(unit.state.spotlight?.opacity).toBe(1);
        if ((unit.state.spotlight?.cutouts.length ?? 0) === 2) {
          sawCrossFadeFrame = true;
        }
      }
    }
    expect(sawCrossFadeFrame).toBe(true);

    // Scene 3 outgoing `slide` transition preserves zoomed `fromState.camera` + `fromState.spotlight`
    expect(scene3.transitionFrames).toBeGreaterThan(0);
    for (let f = scene3.transitionStartFrame; f < scene3.endFrame; f += 1) {
      const trUnit = tl.stateAt(f);
      expect(trUnit.type).toBe("transition");
      if (trUnit.type === "transition") {
        expect(trUnit.transition.kind).toEqual({ type: "slide", direction: "left" });
        expect(trUnit.transition.fromState?.camera?.rect.width).toBeLessThan(960);
        expect(trUnit.transition.fromState?.spotlight?.opacity).toBe(1);
      }
    }

    // Scene 4: zooms & spotlights during `outlook-capex`, eases through mid-release, rests cleanly, and ends with `cut`
    const scene4 = tl.scenes[3];
    expect(scene4).toBeDefined();
    if (scene4 === undefined) {
      return;
    }
    expect(scene4.transition).toEqual({ type: "cut" });
    expect(scene4.transitionFrames).toBe(0);

    const s4Beat1 = scene4.beats[0];
    const s4Beat2 = scene4.beats[1];
    expect(s4Beat1).toBeDefined();
    expect(s4Beat2).toBeDefined();
    if (s4Beat1 === undefined || s4Beat2 === undefined) {
      return;
    }

    const s4ZoomSettledFrame = Math.min(
      s4Beat1.startFrame + Math.ceil(1.3 * video.fps),
      s4Beat1.endFrame - 1,
    );
    const s4ZoomUnit = tl.stateAt(s4ZoomSettledFrame);
    expect(s4ZoomUnit.type).toBe("frame");
    if (s4ZoomUnit.type !== "frame") {
      return;
    }
    const s4ZoomWidth = s4ZoomUnit.state.camera?.rect.width;
    expect(s4ZoomWidth).toBeDefined();
    if (s4ZoomWidth === undefined) {
      return;
    }
    expect(s4ZoomWidth).toBeLessThan(960);
    expect(s4ZoomUnit.state.spotlight?.opacity).toBe(1);

    // Mid-release frame in Scene 4 Beat 2: smoothly easing between zoomed pose and full 960pt resting frame
    const s4MidReleaseFrame = s4Beat2.startFrame + Math.floor(0.125 * video.fps);
    const s4MidReleaseUnit = tl.stateAt(s4MidReleaseFrame);
    expect(s4MidReleaseUnit.type).toBe("frame");
    if (s4MidReleaseUnit.type === "frame") {
      const midWidth = s4MidReleaseUnit.state.camera?.rect.width;
      expect(midWidth).toBeDefined();
      expect(midWidth).toBeGreaterThan(s4ZoomWidth);
      expect(midWidth).toBeLessThan(960);
      expect(s4MidReleaseUnit.state.spotlight?.opacity).toBeGreaterThan(0);
      expect(s4MidReleaseUnit.state.spotlight?.opacity).toBeLessThan(1);
    }

    // After the 0.25s release window at Beat 2 start, camera and spotlight must be released back to resting view
    const releaseFrames = Math.ceil(0.25 * video.fps) + 1;
    const s4ReleasedStart = s4Beat2.startFrame + releaseFrames;
    expect(s4ReleasedStart).toBeLessThan(s4Beat2.endFrame);
    for (let f = s4ReleasedStart; f < s4Beat2.endFrame; f += 1) {
      const postReleaseUnit = tl.stateAt(f);
      expect(postReleaseUnit.type).toBe("frame");
      if (postReleaseUnit.type === "frame") {
        expect(postReleaseUnit.state.camera).toBeUndefined();
        expect(postReleaseUnit.state.spotlight).toBeUndefined();
      }
    }
  }, 30_000);

  it("Scenario 3: passes built CLI `f10 check` and FFmpeg-free `f10 video check --estimate` with PATH='' and stripped TTS keys", async () => {
    const emptyEnv = { PATH: "" } as const;

    const checkRes = await runBuiltBin(
      ["check", "examples/narrated-briefing/slides.ts", "-f", "summary"],
      emptyEnv,
    );
    expect(checkRes.exitCode, checkRes.stderr).toBe(0);
    expect(checkRes.stderr).toBe("");
    expect(checkRes.stdout).toContain("Pages: 4");
    expect(checkRes.stdout).toContain("Errors: 0");
    expect(checkRes.stdout).toContain("Warnings: 0");
    expect(checkRes.stdout).toContain("Emit PDF: ok");

    const videoCheckRes = await runBuiltBin(
      [
        "video",
        "check",
        "examples/narrated-briefing/slides.ts",
        "examples/narrated-briefing/storyboard.ts",
        "--estimate",
        "-f",
        "json",
      ],
      emptyEnv,
    );
    expect(videoCheckRes.exitCode, videoCheckRes.stderr).toBe(0);
    expect(videoCheckRes.stderr).toBe("");

    const parsed = parseVideoCheckJson(videoCheckRes.stdout);
    expect(parsed.hasErrors).toBe(false);
    expect(parsed.durationSource).toBe("estimate");
    expect(parsed.spatial.summary.errorCount).toBe(0);
    expect(parsed.spatial.summary.warningCount).toBe(0);
    expect(parsed.video.errorCount).toBe(0);
    expect(parsed.video.warningCount).toBe(0);
    expect(parsed.video.unreferencedTargets).toEqual([]);
    expect(parsed.video.scenes).toHaveLength(4);

    const allBeats = parsed.video.scenes.flatMap((sc) => sc.beats);
    expect(allBeats).toHaveLength(11);

    const allActions = allBeats.flatMap((b) => b.actions);
    for (const effect of EXPECTED_EFFECTS) {
      expect(
        allActions.some((action) => action.startsWith(`${effect}(`)),
        `expected CLI video check actions to include prefix "${effect}("`,
      ).toBe(true);
    }
  }, 30_000);

  it("Scenario 4: renders draft BT.709 H.264/AAC CFR +faststart MP4 and 11-cue .srt/.vtt sidecars via built CLI", async () => {
    const outDir = makeTempDir("f10-narrated-briefing-");
    const mp4Path = join(outDir, "briefing.mp4");
    const srtPath = join(outDir, "briefing.srt");
    const vttPath = join(outDir, "briefing.vtt");

    const renderRes = await runBuiltBin(
      [
        "video",
        "render",
        "examples/narrated-briefing/slides.ts",
        "examples/narrated-briefing/storyboard.ts",
        "--draft",
        "--estimate",
        "-o",
        mp4Path,
        "--srt",
        srtPath,
        "--vtt",
        vttPath,
        "-f",
        "json",
        "-q",
      ],
      envWithoutTtsKeys(),
    );
    expect(renderRes.exitCode, renderRes.stderr).toBe(0);
    expect(renderRes.stderr).toBe("");

    const parsed = parseVideoRenderJson(renderRes.stdout);
    expect(parsed.quality).toBe("draft");
    expect(parsed.video).toEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(parsed.warningCount).toBe(0);
    expect(parsed.durationSource).toBe("estimate");
    expect(parsed.captionCueCount).toBe(11);
    expect(parsed.totalFrames).toBeGreaterThan(0);

    assertFaststartMoovBeforeMdat(mp4Path);

    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.avgFrameRate).toBe("15/1");
    expect(probe.video.nbReadFrames).toBe(parsed.totalFrames);
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.video.colorRange).toBe("tv");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    const { storyboard } = await loadExampleInputs();
    const srtText = readFileSync(srtPath, "utf8");
    const vttText = readFileSync(vttPath, "utf8");
    assertSidecarCuesMatchStoryboard(srtText, vttText, storyboard);
  }, 60_000);
});
