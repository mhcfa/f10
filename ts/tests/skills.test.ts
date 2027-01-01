import { existsSync, lstatSync, readFileSync, readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const SRC_SKILLS_DIR = resolve(REPO_ROOT, "ts/skills");
const DIST_SKILLS_DIR = resolve(REPO_ROOT, "dist/skills");

const EXPECTED_SKILL_DIRS: readonly string[] = ["f10-reporting", "f10-reporting/references"];

const EXPECTED_SKILL_FILES: readonly string[] = [
  "f10-reporting/SKILL.md",
  "f10-reporting/references/charts.md",
  "f10-reporting/references/diagnostics-and-cli.md",
  "f10-reporting/references/primitives-and-layout.md",
  "f10-reporting/references/tables-and-formatting.md",
  "f10-reporting/references/themes-assets-and-runtime.md",
  "f10-reporting/references/video-audio-and-cli.md",
  "f10-reporting/references/video-motion.md",
  "f10-reporting/references/video-storyboards.md",
];

interface SkillTree {
  readonly dirs: readonly string[];
  readonly files: readonly string[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function compareCodeUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function walkSkillTree(rootDir: string): SkillTree {
  expect(existsSync(rootDir), `missing directory: ${rootDir}`).toBe(true);
  expect(lstatSync(rootDir).isDirectory(), `expected directory: ${rootDir}`).toBe(true);

  const dirs: string[] = [];
  const files: string[] = [];

  function visit(absDir: string, relPrefix: string): void {
    for (const name of readdirSync(absDir)) {
      const absPath = resolve(absDir, name);
      const relPath = relPrefix === "" ? name : `${relPrefix}/${name}`;
      const stat = lstatSync(absPath);
      if (stat.isDirectory()) {
        dirs.push(relPath);
        visit(absPath, relPath);
      } else if (stat.isFile()) {
        files.push(relPath);
      } else {
        throw new Error(`unexpected non-regular entry in skills tree: ${absPath}`);
      }
    }
  }

  visit(rootDir, "");
  dirs.sort(compareCodeUnits);
  files.sort(compareCodeUnits);
  return { dirs, files };
}

describe("packaged agent skills (S25)", () => {
  it("contains the expected non-empty regular skill files in ts/skills", () => {
    const srcTree = walkSkillTree(SRC_SKILLS_DIR);
    expect(srcTree.dirs).toStrictEqual(EXPECTED_SKILL_DIRS);
    expect(srcTree.files).toStrictEqual(EXPECTED_SKILL_FILES);

    for (const relPath of srcTree.files) {
      const bytes = readFileSync(resolve(SRC_SKILLS_DIR, relPath));
      expect(bytes.byteLength, `empty source skill file: ${relPath}`).toBeGreaterThan(0);
    }
  });

  it("copies ts/skills into dist/skills with exact tree and byte-for-byte parity", () => {
    const srcTree = walkSkillTree(SRC_SKILLS_DIR);
    const distTree = walkSkillTree(DIST_SKILLS_DIR);

    expect(distTree.dirs).toStrictEqual(srcTree.dirs);
    expect(distTree.files).toStrictEqual(srcTree.files);

    for (const relPath of srcTree.files) {
      const srcBytes = readFileSync(resolve(SRC_SKILLS_DIR, relPath));
      const distBytes = readFileSync(resolve(DIST_SKILLS_DIR, relPath));
      expect(distBytes.byteLength, `byte length mismatch: ${relPath}`).toBe(srcBytes.byteLength);
      expect(distBytes.equals(srcBytes), `byte content mismatch: ${relPath}`).toBe(true);
    }
  });

  it("wires copy:skills into build:ts and test and publishes dist in package.json", () => {
    const pkg: unknown = JSON.parse(readFileSync(resolve(REPO_ROOT, "package.json"), "utf8"));
    expect(isRecord(pkg)).toBe(true);
    if (!isRecord(pkg)) {
      return;
    }

    const files = pkg.files;
    expect(Array.isArray(files)).toBe(true);
    if (Array.isArray(files)) {
      expect(files).toContain("dist");
      expect(
        files.some(
          (entry) =>
            typeof entry === "string" &&
            entry.startsWith("!") &&
            (entry.startsWith("!dist/skills") || entry.endsWith(".md")),
        ),
      ).toBe(false);
    }

    const scripts = pkg.scripts;
    expect(isRecord(scripts)).toBe(true);
    if (isRecord(scripts)) {
      const copySkills = scripts["copy:skills"];
      expect(typeof copySkills === "string" && copySkills.trim().length > 0).toBe(true);
      expect(scripts["build:ts"]).toMatch(/\bcopy:skills\b/);
      expect(scripts.test).toMatch(/\bcopy:skills\b/);
    }
  });

  it("exposes strictly '.', './node', and './video' package exports with no presets/ or dist/presets/", () => {
    const pkg: unknown = JSON.parse(readFileSync(resolve(REPO_ROOT, "package.json"), "utf8"));
    expect(isRecord(pkg)).toBe(true);
    if (!isRecord(pkg)) {
      return;
    }

    const exportsField = pkg.exports;
    expect(isRecord(exportsField)).toBe(true);
    if (isRecord(exportsField)) {
      expect(Object.keys(exportsField)).toStrictEqual([".", "./node", "./video"]);
    }

    expect(existsSync(resolve(REPO_ROOT, "presets"))).toBe(false);
    expect(existsSync(resolve(REPO_ROOT, "dist/presets"))).toBe(false);
  });

  it("contains zero stale consulting preset references across source and packaged skills", () => {
    expect(
      existsSync(resolve(SRC_SKILLS_DIR, "f10-reporting/references/preset-consulting.md")),
    ).toBe(false);
    expect(
      existsSync(resolve(DIST_SKILLS_DIR, "f10-reporting/references/preset-consulting.md")),
    ).toBe(false);

    for (const relPath of EXPECTED_SKILL_FILES) {
      const content = readFileSync(resolve(SRC_SKILLS_DIR, relPath), "utf8");
      expect(content, `${relPath} should not mention f10-engine/presets/consulting`).not.toContain(
        "f10-engine/presets/consulting",
      );
      expect(content, `${relPath} should not mention createConsulting`).not.toContain(
        "createConsulting",
      );
      expect(content, `${relPath} should not mention preset-consulting.md`).not.toContain(
        "preset-consulting.md",
      );
      expect(content, `${relPath} should not mention consulting CLI topic`).not.toMatch(
        /\bconsulting\b/i,
      );
    }
  });

  it("keeps skill reference contracts synced with Phase 5 validation and package export semantics", () => {
    const diagCli = readFileSync(
      resolve(SRC_SKILLS_DIR, "f10-reporting/references/diagnostics-and-cli.md"),
      "utf8",
    );
    expect(diagCli).toContain("Non-finite numbers (`NaN` or `±Infinity`) throw `INVALID_VALUE`");
    expect(diagCli).toContain(
      "Non-finite numbers in options or `page` selectors throw `INVALID_VALUE`; unknown keys or other malformed inputs throw `INVALID_JSON`.",
    );

    const themesRuntime = readFileSync(
      resolve(SRC_SKILLS_DIR, "f10-reporting/references/themes-assets-and-runtime.md"),
      "utf8",
    );
    expect(themesRuntime).toContain("`assertFiniteDocumentSpec()`");
    for (const token of [
      "cycles",
      "non-plain objects",
      "sparse holes",
      "`undefined` array elements",
      "`toJSON` hooks",
      "`bigint`",
      "`function`",
      "`symbol`",
      "`INVALID_VALUE`",
    ]) {
      expect(themesRuntime, `missing assertFiniteDocumentSpec rejection token: ${token}`).toContain(
        token,
      );
    }

    const skillMd = readFileSync(resolve(SRC_SKILLS_DIR, "f10-reporting/SKILL.md"), "utf8");
    expect(skillMd).toContain(
      'For browser-safe `"f10-engine/video"`, resolve the `"browser"` export condition (`"default"` maps to the Node video bundle).',
    );
    const videoStoryboardsRef = readFileSync(
      resolve(SRC_SKILLS_DIR, "f10-reporting/references/video-storyboards.md"),
      "utf8",
    );
    expect(videoStoryboardsRef).toContain('`"f10-engine/video"`');
    const videoAudioRef = readFileSync(
      resolve(SRC_SKILLS_DIR, "f10-reporting/references/video-audio-and-cli.md"),
      "utf8",
    );
    expect(videoAudioRef).toContain('`"f10-engine/video"`');
  });
});
