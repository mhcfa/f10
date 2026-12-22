import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, resolve } from "node:path";

import type { FontFaceInfo } from "../audit.js";
import { F10Error } from "../errors.js";
import { assertLiveFontSet, FontSet } from "../runtime.js";
import type { FontSourceResolver } from "../runtime.js";
import type { ThemeSpec } from "../spec.js";
import { appendFallbackFonts } from "../theme.js";
import {
  assertOptionalBaseDir,
  assertPlainOptions,
  defineDataProperty,
  formatMapKey,
  getOwnProperty,
  isPlainRecord,
  parseBaseDirOptions,
} from "../validate.js";
import { initNode } from "./wasm.js";

export interface BaseDirOptions {
  readonly baseDir?: string;
}

export interface LoadFontsOptions {
  /** Whether to preload the bundled Latin variable fonts (`Instrument Sans`, `JetBrains Mono`, `Newsreader`). Defaults to `true`. */
  readonly bundledLatin?: boolean;
  readonly baseDir?: string;
}

export type FallbackFontPaths = Readonly<Record<string, string | readonly string[]>>;

const FONT_FILE_EXTENSIONS: ReadonlySet<string> = new Set([".ttf", ".otf", ".ttc", ".otc"]);
const LOAD_FONTS_OPTION_KEYS: ReadonlySet<string> = new Set(["bundledLatin", "baseDir"]);

function compareCodeUnits(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function resolveFontFilePath(filePath: string, baseDir?: string): string {
  if (typeof filePath !== "string") {
    throw new F10Error("INVALID_VALUE", "font file path must be a string");
  }
  if (filePath.trim().length === 0) {
    throw new F10Error("INVALID_FONT", "font file path must not be empty or whitespace-only");
  }
  const validatedBaseDir = assertOptionalBaseDir(baseDir);
  return resolve(validatedBaseDir ?? process.cwd(), filePath);
}

/**
 * Lists top-level `.ttf`, `.otf`, `.ttc`, and `.otc` regular files (following symlinks, ignoring
 * non-font files and subdirectories) inside `dirPath` in deterministic UTF-16 code-unit order.
 */
export function listFontDirFiles(dirPath: string, baseDir?: string): readonly string[] {
  if (typeof dirPath !== "string") {
    throw new F10Error("INVALID_VALUE", "font directory path must be a string");
  }
  if (dirPath.trim().length === 0) {
    throw new F10Error("INVALID_FONT", "font directory path must not be empty or whitespace-only");
  }
  const validatedBaseDir = assertOptionalBaseDir(baseDir);
  const resolvedDir = resolve(validatedBaseDir ?? process.cwd(), dirPath);

  let dirStats: ReturnType<typeof statSync>;
  try {
    dirStats = statSync(resolvedDir);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_FONT",
      `failed to read font directory "${dirPath}" (resolved: "${resolvedDir}")`,
      { cause: err },
    );
  }
  if (!dirStats.isDirectory()) {
    throw new F10Error(
      "INVALID_FONT",
      `font directory path "${dirPath}" (resolved: "${resolvedDir}") is not a directory`,
    );
  }

  let entries: string[];
  try {
    entries = readdirSync(resolvedDir);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_FONT",
      `failed to read font directory "${dirPath}" (resolved: "${resolvedDir}")`,
      { cause: err },
    );
  }
  entries.sort(compareCodeUnits);

  const fontPaths: string[] = [];
  for (const name of entries) {
    if (!FONT_FILE_EXTENSIONS.has(extname(name).toLowerCase())) {
      continue;
    }
    const displayPath = join(dirPath, name);
    const resolvedEntry = join(resolvedDir, name);
    let entryStats: ReturnType<typeof statSync>;
    try {
      entryStats = statSync(resolvedEntry);
    } catch (err: unknown) {
      throw new F10Error(
        "INVALID_FONT",
        `failed to read font file "${displayPath}" (resolved: "${resolvedEntry}")`,
        { cause: err },
      );
    }
    if (entryStats.isDirectory()) {
      continue;
    }
    if (!entryStats.isFile()) {
      throw new F10Error(
        "INVALID_FONT",
        `font file "${displayPath}" (resolved: "${resolvedEntry}") is not a regular file`,
      );
    }
    fontPaths.push(displayPath);
  }

  if (fontPaths.length === 0) {
    throw new F10Error(
      "INVALID_FONT",
      `font directory "${dirPath}" (resolved: "${resolvedDir}") contains no font files (.ttf, .otf, .ttc, .otc)`,
    );
  }
  return fontPaths;
}

function readFontFileBytes(filePath: string, resolvedPath: string): Uint8Array {
  let stats: ReturnType<typeof statSync>;
  try {
    stats = statSync(resolvedPath);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_FONT",
      `failed to read font file "${filePath}" (resolved: "${resolvedPath}")`,
      { cause: err },
    );
  }
  if (!stats.isFile()) {
    throw new F10Error(
      "INVALID_FONT",
      `font file "${filePath}" (resolved: "${resolvedPath}") is not a regular file`,
    );
  }
  try {
    return readFileSync(resolvedPath);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_FONT",
      `failed to read font file "${filePath}" (resolved: "${resolvedPath}")`,
      { cause: err },
    );
  }
}

/**
 * Creates a Node disk resolver for `BuiltDocument.fonts` (`file` and `dir` entries) resolved
 * relative to `baseDir ?? process.cwd()`.
 *
 * @internal
 */
export function createNodeFontSourceResolver(baseDir?: string): FontSourceResolver {
  return {
    resolveFile(filePath: string): Uint8Array {
      const resolvedPath = resolveFontFilePath(filePath, baseDir);
      return readFontFileBytes(filePath, resolvedPath);
    },
    resolveDir(dirPath: string): readonly Uint8Array[] {
      const filePaths = listFontDirFiles(dirPath, baseDir);
      return filePaths.map((entryPath) =>
        readFontFileBytes(entryPath, resolveFontFilePath(entryPath, baseDir)),
      );
    },
  };
}

/**
 * Reads a CLI `--font <path>` entry (auto-detecting regular file vs. directory via `statSync`)
 * relative to `baseDir ?? process.cwd()`, failing fast with `F10Error("INVALID_FONT")` on blank,
 * missing, empty-directory, broken-symlink, or non-regular paths.
 *
 * @internal
 */
export function readFontPathBytes(fontPath: string, baseDir?: string): readonly Uint8Array[] {
  if (typeof fontPath !== "string") {
    throw new F10Error("INVALID_VALUE", "font path must be a string");
  }
  if (fontPath.trim().length === 0) {
    throw new F10Error("INVALID_FONT", "font path must not be empty or whitespace-only");
  }
  const validatedBaseDir = assertOptionalBaseDir(baseDir);
  const resolvedPath = resolve(validatedBaseDir ?? process.cwd(), fontPath);

  let stats: ReturnType<typeof statSync>;
  try {
    stats = statSync(resolvedPath);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_FONT",
      `failed to read font path "${fontPath}" (resolved: "${resolvedPath}")`,
      { cause: err },
    );
  }

  if (stats.isDirectory()) {
    const filePaths = listFontDirFiles(fontPath, validatedBaseDir);
    return filePaths.map((entryPath) =>
      readFontFileBytes(entryPath, resolveFontFilePath(entryPath, validatedBaseDir)),
    );
  }

  if (stats.isFile()) {
    return [readFontFileBytes(fontPath, resolvedPath)];
  }

  throw new F10Error(
    "INVALID_FONT",
    `font path "${fontPath}" (resolved: "${resolvedPath}") is not a regular file or directory`,
  );
}

/**
 * Reads a font file from disk and registers its faces into an existing `FontSet`.
 */
export function loadFontFile(
  fontSet: FontSet,
  filePath: string,
  options?: BaseDirOptions,
): readonly FontFaceInfo[] {
  initNode();
  assertLiveFontSet(fontSet);
  const baseDir = parseBaseDirOptions(options, "loadFontFile options");
  const resolvedPath = resolveFontFilePath(filePath, baseDir);
  const bytes = readFontFileBytes(filePath, resolvedPath);
  return fontSet.register(bytes);
}

/**
 * Loads one or more font files from disk into a fresh `FontSet` (preloaded with bundled Latin
 * fonts by default unless `options.bundledLatin` is `false`).
 */
export function loadFonts(paths: readonly string[], options?: LoadFontsOptions): FontSet {
  initNode();
  const rawPaths: unknown = paths;
  if (!Array.isArray(rawPaths)) {
    throw new F10Error("INVALID_VALUE", "loadFonts expects an array of font file paths");
  }
  const validatedOptions = assertPlainOptions(options, "loadFonts options", LOAD_FONTS_OPTION_KEYS);
  const baseDir =
    validatedOptions !== undefined
      ? assertOptionalBaseDir(getOwnProperty(validatedOptions, "baseDir"))
      : undefined;
  const rawBundledLatin =
    validatedOptions !== undefined ? getOwnProperty(validatedOptions, "bundledLatin") : undefined;
  if (rawBundledLatin !== undefined && typeof rawBundledLatin !== "boolean") {
    throw new F10Error(
      "INVALID_VALUE",
      "loadFonts bundledLatin option must be a boolean when provided",
    );
  }
  const bundledLatin = rawBundledLatin ?? true;

  const loadedBytes: Uint8Array[] = [];
  for (const item of rawPaths) {
    if (typeof item !== "string") {
      throw new F10Error("INVALID_VALUE", "loadFonts path entries must be strings");
    }
    const resolvedPath = resolveFontFilePath(item, baseDir);
    loadedBytes.push(readFontFileBytes(item, resolvedPath));
  }

  const fontSet = bundledLatin ? FontSet.withBundledLatin() : new FontSet();
  try {
    for (const bytes of loadedBytes) {
      fontSet.register(bytes);
    }
    return fontSet;
  } catch (err: unknown) {
    fontSet.dispose();
    throw err;
  }
}

/**
 * Atomically loads fallback font files from disk into `fontSet` (registering each deduplicated
 * resolved file path once) and returns a new `ThemeSpec` with discovered family names appended
 * to the target roles without duplicates. Never mutates `base`, and aborts without mutating
 * `fontSet` if handle liveness, role validation, disk reads, or font decoding fail.
 */
export function withFallbackFonts(
  base: ThemeSpec,
  fontSet: FontSet,
  fallbacks: FallbackFontPaths,
  options?: BaseDirOptions,
): ThemeSpec {
  initNode();
  assertLiveFontSet(fontSet);
  const baseDir = parseBaseDirOptions(options, "withFallbackFonts options");
  if (!isPlainRecord(fallbacks)) {
    throw new F10Error("INVALID_VALUE", "withFallbackFonts fallbacks must be an object");
  }

  // Validate and normalize `base` upfront so invalid base themes or stripped `undefined` roles
  // abort before role checks, disk I/O, or `fontSet` mutation.
  const validatedBase = appendFallbackFonts(base, {});

  const roleResolvedPaths: {
    readonly role: string;
    readonly resolvedPaths: readonly string[];
  }[] = [];
  const rawPathByResolved = new Map<string, string>();

  for (const [role, entry] of Object.entries(fallbacks)) {
    if (entry === undefined) {
      continue;
    }
    if (!Object.hasOwn(validatedBase.fonts, role)) {
      const astPath = formatMapKey("fonts", role);
      throw new F10Error("UNKNOWN_FONT_ROLE", `unknown font role \`${role}\` at \`${astPath}\``, {
        astPath,
      });
    }

    let rawPaths: readonly string[];
    if (typeof entry === "string") {
      rawPaths = [entry];
    } else if (Array.isArray(entry)) {
      const validated: string[] = [];
      for (const item of entry) {
        if (typeof item !== "string") {
          throw new F10Error(
            "INVALID_VALUE",
            `fallback font paths for role "${role}" must contain only strings`,
          );
        }
        validated.push(item);
      }
      rawPaths = validated;
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `fallback font entry for role "${role}" must be a file path string or string array`,
      );
    }

    const resolvedPaths: string[] = [];
    for (const filePath of rawPaths) {
      const resolvedPath = resolveFontFilePath(filePath, baseDir);
      resolvedPaths.push(resolvedPath);
      if (!rawPathByResolved.has(resolvedPath)) {
        rawPathByResolved.set(resolvedPath, filePath);
      }
    }
    roleResolvedPaths.push({ role, resolvedPaths });
  }

  // Read every unique file from disk before mutating `fontSet`.
  const uniqueBytes = new Map<string, Uint8Array>();
  for (const [resolvedPath, originalPath] of rawPathByResolved) {
    uniqueBytes.set(resolvedPath, readFontFileBytes(originalPath, resolvedPath));
  }

  // When loading multiple unique files, validate all blobs in a disposable staging FontSet so
  // corrupt font bytes in a later file cannot partially mutate the caller's FontSet.
  if (uniqueBytes.size > 1) {
    const staging = new FontSet();
    try {
      for (const bytes of uniqueBytes.values()) {
        staging.register(bytes);
      }
    } finally {
      staging.dispose();
    }
  }

  const familiesByResolvedPath = new Map<string, readonly string[]>();
  for (const [resolvedPath, bytes] of uniqueBytes) {
    const addedFaces = fontSet.register(bytes);
    const families: string[] = [];
    for (const face of addedFaces) {
      if (!families.includes(face.family)) {
        families.push(face.family);
      }
    }
    familiesByResolvedPath.set(resolvedPath, families);
  }

  const fallbackFamilies: Record<string, readonly string[]> = {};
  for (const { role, resolvedPaths } of roleResolvedPaths) {
    const families: string[] = [];
    for (const resolvedPath of resolvedPaths) {
      const discovered = familiesByResolvedPath.get(resolvedPath);
      if (discovered !== undefined) {
        for (const family of discovered) {
          if (!families.includes(family)) {
            families.push(family);
          }
        }
      }
    }
    defineDataProperty(fallbackFamilies, role, families);
  }

  return appendFallbackFonts(validatedBase, fallbackFamilies);
}
