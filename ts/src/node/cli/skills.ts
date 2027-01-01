import {
  cpSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
} from "node:fs";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

import { describeError, formatUnknownValue } from "../../errors.js";

export type GuideReferenceTopicName =
  | "layout"
  | "tables"
  | "charts"
  | "themes"
  | "diagnostics"
  | "video"
  | "video-motion"
  | "video-audio";
export type GuideTopicName = GuideReferenceTopicName | "all";

export interface GuideReferenceTopicEntry {
  readonly name: GuideReferenceTopicName;
  readonly relativePath: string;
  readonly summary: string;
}

export interface GuideAllTopicEntry {
  readonly name: "all";
  readonly summary: string;
}

export type GuideTopicEntry = GuideReferenceTopicEntry | GuideAllTopicEntry;

export type GuideMode =
  | { readonly kind: "overview" }
  | { readonly kind: "list" }
  | { readonly kind: "topic"; readonly topic: GuideTopicName };

export type OverwritePolicy = "error" | "replace";

export const GUIDE_REFERENCE_TOPICS: readonly GuideReferenceTopicEntry[] = [
  {
    name: "layout",
    relativePath: "references/primitives-and-layout.md",
    summary: "Primitives, NodeSpec.id, builders, shorthands, diagram, and BoxConstraints",
  },
  {
    name: "tables",
    relativePath: "references/tables-and-formatting.md",
    summary: "Tables, style/column solver, ValueFormatSpec, and exhibit composition",
  },
  {
    name: "charts",
    relativePath: "references/charts.md",
    summary: "18 chart presets, frame chrome, categorical/XY overlay marks, and clipping",
  },
  {
    name: "themes",
    relativePath: "references/themes-assets-and-runtime.md",
    summary: "Themes, bundled fonts, assets, browser/Node runtimes, and boundary guards",
  },
  {
    name: "diagnostics",
    relativePath: "references/diagnostics-and-cli.md",
    summary: "Audit facade, Markdown maps, PDF/PPTX/PNG export, errors, and CLI",
  },
  {
    name: "video",
    relativePath: "references/video-storyboards.md",
    summary: "Video entrypoints, storyboards, canvas presets, and 30 target selectors",
  },
  {
    name: "video-motion",
    relativePath: "references/video-motion.md",
    summary: "7 motion actions, camera zoom, cross-page transitions, and semantic morph",
  },
  {
    name: "video-audio",
    relativePath: "references/video-audio-and-cli.md",
    summary: "Music mixing, beat audio, captions, and video CLI (audit & VideoError)",
  },
];

export const GUIDE_TOPICS: readonly GuideTopicEntry[] = [
  ...GUIDE_REFERENCE_TOPICS,
  {
    name: "all",
    summary: "Concatenated SKILL.md and all reference guides",
  },
];

const GUIDE_TOPIC_BY_NAME: ReadonlyMap<string, GuideTopicEntry> = new Map(
  GUIDE_TOPICS.map((entry) => [entry.name, entry]),
);

const GUIDE_REFERENCE_BY_NAME: ReadonlyMap<GuideReferenceTopicName, GuideReferenceTopicEntry> =
  new Map(GUIDE_REFERENCE_TOPICS.map((entry) => [entry.name, entry]));

const SKILL_NAME = "f10-reporting";
const SKILL_OVERVIEW_FILE = "SKILL.md";
const GUIDE_ALL_SEPARATOR = "\n\n---\n\n";

/**
 * Error thrown when reading packaged `f10-reporting` skill resources or initializing them fails.
 */
export class CliSkillError extends Error {
  override readonly name = "CliSkillError";
}

export function isGuideTopicName(value: string): value is GuideTopicName {
  return GUIDE_TOPIC_BY_NAME.has(value);
}

/**
 * Resolves `<packageRoot>/dist/skills/f10-reporting`.
 */
function resolveSkillResourceDir(packageRoot: string): string {
  return join(packageRoot, "dist", "skills", SKILL_NAME);
}

function assertSkillResourceDir(packageRoot: string): string {
  const skillDir = resolveSkillResourceDir(packageRoot);
  let stats: ReturnType<typeof statSync>;
  try {
    stats = statSync(skillDir);
  } catch (err: unknown) {
    throw new CliSkillError(
      `packaged ${SKILL_NAME} skill directory not found at "${skillDir}": ${describeError(err)}`,
      { cause: err },
    );
  }
  if (!stats.isDirectory()) {
    throw new CliSkillError(`packaged ${SKILL_NAME} skill path "${skillDir}" is not a directory`);
  }
  return skillDir;
}

function readSkillFile(skillDir: string, relativePath: string): string {
  const filePath = join(skillDir, relativePath);
  let stats: ReturnType<typeof statSync>;
  try {
    stats = statSync(filePath);
  } catch (err: unknown) {
    throw new CliSkillError(
      `missing packaged skill file "${relativePath}" (resolved: "${filePath}"): ${describeError(err)}`,
      { cause: err },
    );
  }
  if (!stats.isFile()) {
    throw new CliSkillError(
      `packaged skill path "${relativePath}" (resolved: "${filePath}") is not a file`,
    );
  }
  try {
    return readFileSync(filePath, "utf8");
  } catch (err: unknown) {
    throw new CliSkillError(
      `failed to read packaged skill file "${relativePath}" (resolved: "${filePath}"): ${describeError(err)}`,
      { cause: err },
    );
  }
}

function ensureTrailingNewline(content: string): string {
  return content.endsWith("\n") ? content : `${content}\n`;
}

function stripTrailingNewlines(content: string): string {
  return content.replace(/(?:\r?\n)+$/, "");
}

/**
 * Formats the deterministic topic list for `f10 guide --list`.
 */
function formatGuideTopicList(): string {
  const padWidth = Math.max(...GUIDE_TOPICS.map((entry) => entry.name.length));
  const lines = ["Available f10 guide topics:", ""];
  for (const entry of GUIDE_TOPICS) {
    lines.push(`  ${entry.name.padEnd(padWidth)}  ${entry.summary}`);
  }
  lines.push("", 'Run "f10 guide" for SKILL.md overview, or "f10 guide <topic>" for a reference.');
  return `${lines.join("\n")}\n`;
}

function renderAllGuides(skillDir: string): string {
  const parts: string[] = [stripTrailingNewlines(readSkillFile(skillDir, SKILL_OVERVIEW_FILE))];
  for (const entry of GUIDE_REFERENCE_TOPICS) {
    parts.push(stripTrailingNewlines(readSkillFile(skillDir, entry.relativePath)));
  }
  return `${parts.join(GUIDE_ALL_SEPARATOR)}\n`;
}

/**
 * Renders stdout text for `f10 guide` from `<packageRoot>/dist/skills/f10-reporting`.
 */
export function renderGuide(mode: GuideMode, packageRoot: string): string {
  if (mode.kind === "list") {
    return formatGuideTopicList();
  }

  const skillDir = assertSkillResourceDir(packageRoot);

  switch (mode.kind) {
    case "overview":
      return ensureTrailingNewline(readSkillFile(skillDir, SKILL_OVERVIEW_FILE));
    case "topic": {
      if (mode.topic === "all") {
        return renderAllGuides(skillDir);
      }
      const entry = GUIDE_REFERENCE_BY_NAME.get(mode.topic);
      if (entry === undefined) {
        throw new CliSkillError(`unknown guide topic "${mode.topic}"`);
      }
      return ensureTrailingNewline(readSkillFile(skillDir, entry.relativePath));
    }
    default: {
      const unreachable: never = mode;
      throw new CliSkillError(`unexpected guide mode: ${formatUnknownValue(unreachable)}`);
    }
  }
}

function getErrorCode(err: unknown): unknown {
  return typeof err === "object" && err !== null ? Reflect.get(err, "code") : undefined;
}

function canonicalizeWithNearestAncestor(inputPath: string): string {
  const missingSegments: string[] = [];
  let cursor = resolve(inputPath);

  while (true) {
    try {
      const realCursor = realpathSync.native(cursor);
      return missingSegments.length === 0
        ? realCursor
        : join(realCursor, ...missingSegments.toReversed());
    } catch (err: unknown) {
      const code = getErrorCode(err);
      if (code !== "ENOENT" && code !== "ENOTDIR") {
        throw new CliSkillError(`failed to resolve path "${inputPath}": ${describeError(err)}`, {
          cause: err,
        });
      }

      const parent = dirname(cursor);
      if (parent === cursor) {
        return missingSegments.length === 0
          ? cursor
          : join(cursor, ...missingSegments.toReversed());
      }
      missingSegments.push(basename(cursor));
      cursor = parent;
    }
  }
}

function canonicalEntryPath(absPath: string): string {
  const parent = dirname(absPath);
  if (parent === absPath) {
    return canonicalizeWithNearestAncestor(absPath);
  }
  return join(canonicalizeWithNearestAncestor(parent), basename(absPath));
}

function isSameOrInside(candidate: string, ancestor: string): boolean {
  const rel = relative(ancestor, candidate);
  return rel === "" || (rel !== ".." && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));
}

export interface InitAgentSkillOptions {
  readonly cwd: string;
  readonly packageRoot: string;
  readonly dest?: string;
  readonly overwrite: OverwritePolicy;
}

/**
 * Copies the packaged `f10-reporting` skill tree into `<dest>/.agents/skills/f10-reporting`,
 * refusing self-copy overlaps with `packageRoot` or `skillResourceDir` even when
 * `overwrite === "replace"`.
 *
 * Returns the resolved target directory path written.
 */
export function initAgentSkill(options: InitAgentSkillOptions): string {
  const skillResourceDir = assertSkillResourceDir(options.packageRoot);
  readSkillFile(skillResourceDir, SKILL_OVERVIEW_FILE);

  const resolvedPackageRoot = resolve(options.packageRoot);
  const resolvedSkillDir = resolve(skillResourceDir);
  const canonicalPackageRoot = canonicalizeWithNearestAncestor(resolvedPackageRoot);
  const canonicalPackageRootEntry = canonicalEntryPath(resolvedPackageRoot);
  const canonicalSkillDir = canonicalizeWithNearestAncestor(resolvedSkillDir);
  const canonicalSkillDirEntry = canonicalEntryPath(resolvedSkillDir);

  const resolvedDest =
    options.dest !== undefined ? resolve(options.cwd, options.dest) : resolve(options.cwd);
  const targetDir = join(resolvedDest, ".agents", "skills", SKILL_NAME);

  const canonicalDest = canonicalizeWithNearestAncestor(resolvedDest);
  const canonicalTargetParent = canonicalizeWithNearestAncestor(dirname(targetDir));
  const canonicalTargetEntry = join(canonicalTargetParent, basename(targetDir));
  const canonicalTargetDir = canonicalizeWithNearestAncestor(targetDir);

  const protectedRoots = [
    canonicalPackageRoot,
    canonicalPackageRootEntry,
    canonicalSkillDir,
    canonicalSkillDirEntry,
  ] as const;
  const targetCandidates = [
    canonicalDest,
    canonicalTargetParent,
    canonicalTargetEntry,
    canonicalTargetDir,
  ] as const;
  const deletionRoots = [canonicalTargetEntry, canonicalTargetDir] as const;

  const overlapsProtected =
    targetCandidates.some((candidate) =>
      protectedRoots.some((root) => isSameOrInside(candidate, root)),
    ) ||
    protectedRoots.some((root) =>
      deletionRoots.some((deletionRoot) => isSameOrInside(root, deletionRoot)),
    );

  if (overlapsProtected) {
    throw new CliSkillError(
      `refusing to initialize ${SKILL_NAME} skill into "${targetDir}" because it overlaps the f10 package root or packaged skill directory`,
    );
  }

  try {
    const destStat = statSync(resolvedDest, { throwIfNoEntry: false });
    if (destStat !== undefined && !destStat.isDirectory()) {
      throw new CliSkillError(`destination path "${resolvedDest}" is not a directory`);
    }

    const existing = lstatSync(targetDir, { throwIfNoEntry: false });
    if (existing !== undefined) {
      switch (options.overwrite) {
        case "replace":
          rmSync(targetDir, { recursive: true, force: true });
          break;
        case "error":
          if (existing.isDirectory()) {
            if (readdirSync(targetDir).length > 0) {
              throw new CliSkillError(
                `target skill directory "${targetDir}" already exists and is not empty (pass --force to replace)`,
              );
            }
          } else {
            const kind = existing.isSymbolicLink() ? "symlink" : "file";
            throw new CliSkillError(
              `target skill path "${targetDir}" already exists as a ${kind} (pass --force to replace)`,
            );
          }
          break;
        default: {
          const unreachable: never = options.overwrite;
          throw new CliSkillError(
            `unexpected overwrite policy: ${formatUnknownValue(unreachable)}`,
          );
        }
      }
    }

    mkdirSync(dirname(targetDir), { recursive: true });
    cpSync(skillResourceDir, targetDir, { recursive: true, force: true, dereference: true });
  } catch (err: unknown) {
    if (err instanceof CliSkillError) {
      throw err;
    }
    throw new CliSkillError(
      `failed to initialize ${SKILL_NAME} skill in "${targetDir}": ${describeError(err)}`,
      { cause: err },
    );
  }

  return targetDir;
}
