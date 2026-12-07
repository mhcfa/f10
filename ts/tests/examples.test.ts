import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, describe, expect, it } from "vitest";

import { DIAGNOSTIC_CODES } from "../src/index.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const EXAMPLE_DIR = resolve(REPO_ROOT, "examples/meridian-grid");
const EXAMPLE_ZH_DIR = resolve(REPO_ROOT, "examples/meridian-grid-zh");
const EXAMPLE_ZH_FONTS_DIR = resolve(EXAMPLE_ZH_DIR, "fonts");

const tempDirs: string[] = [];

afterAll(() => {
  for (const dir of tempDirs) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function makeTempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), "f10-examples-"));
  tempDirs.push(dir);
  return dir;
}

function runCli(args: readonly string[]): {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
} {
  const result = spawnSync(process.execPath, [DIST_BIN_PATH, ...args], {
    cwd: REPO_ROOT,
    encoding: "utf8",
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

describe("examples/meridian-grid E2E showcase", () => {
  it("checks and deterministically renders deck-16x9.ts (14 pages incl. Letter A-1)", () => {
    const input = resolve(EXAMPLE_DIR, "deck-16x9.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed: unknown = JSON.parse(check.stdout);
    expect(isRecord(parsed)).toBe(true);
    if (!isRecord(parsed) || !isRecord(parsed.summary)) {
      return;
    }
    expect(parsed.summary.pageCount).toBe(14);
    expect(parsed.summary.errorCount).toBe(0);
    expect(parsed.summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    for (const preset of [
      "timelineBars",
      "stackedTimelineBars",
      "groupedBars",
      "varianceBridge",
      "multiScenarioLines",
      "horizontalBars",
      "groupedHorizontalBars",
      "footballField",
    ]) {
      expect(layout.stdout).toContain(`| ${preset} | plotBox:`);
    }

    const outDir = makeTempDir();
    const pdfA = join(outDir, "deck-a.pdf");
    const pdfB = join(outDir, "deck-b.pdf");
    const renderA = runCli(["render", input, "-o", pdfA]);
    const renderB = runCli(["render", input, "-o", pdfB]);
    expect(renderA.status, renderA.stderr).toBe(0);
    expect(renderB.status, renderB.stderr).toBe(0);

    const bytesA = readFileSync(pdfA);
    const bytesB = readFileSync(pdfB);
    expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(bytesA.equals(bytesB)).toBe(true);
  });

  it("renders brief-4x5.ts (5 pages) and raw-f10 tearsheet-letter.ts (2 pages, zero preset imports)", () => {
    const tearsheetSrc = readFileSync(resolve(EXAMPLE_DIR, "tearsheet-letter.ts"), "utf8");
    expect(tearsheetSrc).not.toContain("f10/presets/");

    const outDir = makeTempDir();
    for (const entry of [
      { file: "brief-4x5.ts", pages: 5 },
      { file: "tearsheet-letter.ts", pages: 2 },
    ]) {
      const input = resolve(EXAMPLE_DIR, entry.file);
      const check = runCli(["check", input, "-f", "json"]);
      expect(check.status, check.stderr).toBe(0);
      const parsed: unknown = JSON.parse(check.stdout);
      expect(isRecord(parsed)).toBe(true);
      if (isRecord(parsed) && isRecord(parsed.summary)) {
        expect(parsed.summary.pageCount).toBe(entry.pages);
        expect(parsed.summary.errorCount).toBe(0);
        expect(parsed.summary.canEmitPdf).toBe(true);
      }

      const outPath = join(outDir, `${entry.file}.pdf`);
      const render = runCli(["render", input, "-o", outPath]);
      expect(render.status, render.stderr).toBe(0);
      expect(readFileSync(outPath).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    }
  });

  it("triggers all 7 DiagnosticCodes on broken-xray.ts, blocks strict render, and emits debug X-ray PDF", () => {
    const input = resolve(EXAMPLE_DIR, "broken-xray.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(1);

    const parsed: unknown = JSON.parse(check.stdout);
    expect(isRecord(parsed)).toBe(true);
    if (
      !isRecord(parsed) ||
      !isRecord(parsed.summary) ||
      !isRecord(parsed.summary.diagnosticsByCode)
    ) {
      return;
    }
    expect(parsed.summary.canEmitPdf).toBe(false);
    expect(Object.keys(parsed.summary.diagnosticsByCode).toSorted()).toStrictEqual(
      [...DIAGNOSTIC_CODES].toSorted(),
    );

    const outDir = makeTempDir();
    const blockedPath = join(outDir, "blocked.pdf");
    const blocked = runCli(["render", input, "-o", blockedPath]);
    expect(blocked.status).toBe(1);
    expect(blocked.stderr).toContain("EMIT_BLOCKED");
    expect(existsSync(blockedPath)).toBe(false);

    const debugPath = join(outDir, "debug.pdf");
    const debug = runCli(["render", input, "--debug", "-o", debugPath]);
    expect(debug.status, debug.stderr).toBe(0);
    expect(readFileSync(debugPath).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
  });
});

describe("examples/meridian-grid-zh E2E showcase", () => {
  it("checks deck-16x9.ts, brief-4x5.ts, and raw-f10 tearsheet-letter.ts cleanly via --font-dir", () => {
    const tearsheetSrc = readFileSync(resolve(EXAMPLE_ZH_DIR, "tearsheet-letter.ts"), "utf8");
    expect(tearsheetSrc).not.toContain("f10/presets/");

    for (const entry of [
      { file: "deck-16x9.ts", pages: 14 },
      { file: "brief-4x5.ts", pages: 5 },
      { file: "tearsheet-letter.ts", pages: 2 },
    ]) {
      const input = resolve(EXAMPLE_ZH_DIR, entry.file);
      const check = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "json"]);
      expect(check.status, `${entry.file}: ${check.stderr}`).toBe(0);

      const parsed: unknown = JSON.parse(check.stdout);
      expect(isRecord(parsed)).toBe(true);
      if (!isRecord(parsed) || !isRecord(parsed.summary)) {
        return;
      }
      expect(parsed.summary.pageCount).toBe(entry.pages);
      expect(parsed.summary.errorCount).toBe(0);
      expect(parsed.summary.warningCount).toBe(0);
      expect(parsed.summary.canEmitPdf).toBe(true);
    }
  }, 30_000);
});
