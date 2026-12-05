import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import type { FontFaceInfo } from "../audit.js";
import { F10Error } from "../errors.js";
import { assertLiveFontSet, FontSet } from "../runtime.js";
import type { ThemeSpec } from "../spec.js";
import { appendFallbackFonts } from "../theme.js";
import { defineDataProperty, formatMapKey, isPlainRecord } from "../validate.js";
import { initNode } from "./wasm.js";

export interface BaseDirOptions {
  readonly baseDir?: string;
}

export interface LoadFontsOptions {
  /** Whether to preload the bundled Latin fonts (`Instrument Sans`, `IBM Plex Mono`, `Newsreader 16pt`). Defaults to `true`. */
  readonly bundledLatin?: boolean;
  readonly baseDir?: string;
}

export type FallbackFontPaths = Readonly<Record<string, string | readonly string[]>>;

function resolveFontFilePath(filePath: string, baseDir?: string): string {
  if (typeof filePath !== "string") {
    throw new F10Error("INVALID_VALUE", "font file path must be a string");
  }
  if (filePath.trim().length === 0) {
    throw new F10Error("INVALID_FONT", "font file path must not be empty or whitespace-only");
  }
  return resolve(baseDir ?? process.cwd(), filePath);
}

function readFontFileBytes(filePath: string, resolvedPath: string): Uint8Array {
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
 * Reads a font file from disk and registers its faces into an existing `FontSet`.
 */
export function loadFontFile(
  fontSet: FontSet,
  filePath: string,
  options?: BaseDirOptions,
): readonly FontFaceInfo[] {
  initNode();
  assertLiveFontSet(fontSet);
  const resolvedPath = resolveFontFilePath(filePath, options?.baseDir);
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

  const loadedBytes: Uint8Array[] = [];
  for (const item of rawPaths) {
    if (typeof item !== "string") {
      throw new F10Error("INVALID_VALUE", "loadFonts path entries must be strings");
    }
    const resolvedPath = resolveFontFilePath(item, options?.baseDir);
    loadedBytes.push(readFontFileBytes(item, resolvedPath));
  }

  const fontSet = (options?.bundledLatin ?? true) ? FontSet.withBundledLatin() : new FontSet();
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
      const resolvedPath = resolveFontFilePath(filePath, options?.baseDir);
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
  // corrupt/variable font bytes in a later file cannot partially mutate the caller's FontSet.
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
