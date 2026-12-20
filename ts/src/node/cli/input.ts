import { readFileSync, statSync } from "node:fs";
import { dirname, extname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import { F10Error, describeError, rehydrateF10Error } from "../../errors.js";
import { isPlainRecord } from "../../validate.js";
import { normalizeStoryboardSpec } from "../../video/builders.js";
import type { StoryboardSpec } from "../../video/spec.js";
import { rehydrateVideoError } from "../video/errors.js";

const MODULE_EXTENSIONS: ReadonlySet<string> = new Set([".js", ".mjs", ".cjs", ".ts", ".mts"]);

export interface CliInputSourceIo {
  readonly cwd: string;
  readonly readStdin: () => Promise<string>;
}

export interface LoadedDocumentInput {
  readonly document: object;
  readonly baseDir: string;
}

export interface LoadedStoryboardInput {
  readonly storyboard: StoryboardSpec;
  readonly baseDir: string;
}

/**
 * Error thrown when a CLI input file/stdin/module cannot be read, has an unsupported extension,
 * or exports an invalid value or failing factory.
 */
export class CliInputError extends Error {
  override readonly name = "CliInputError";
}

function rethrowKnownDomainError(err: unknown): void {
  const f10Err = rehydrateF10Error(err);
  if (f10Err !== undefined) {
    throw f10Err;
  }
  const videoErr = rehydrateVideoError(err);
  if (videoErr !== undefined) {
    throw videoErr;
  }
}

function parseJsonObject(raw: string, sourceLabel: string, expectedKind: string): object {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (err: unknown) {
    throw new F10Error("INVALID_JSON", `invalid JSON in ${sourceLabel}: ${describeError(err)}`, {
      cause: err,
    });
  }
  if (!isPlainRecord(parsed)) {
    throw new CliInputError(`input ${sourceLabel} must be a JSON object (${expectedKind})`);
  }
  return parsed;
}

async function loadModuleObject(
  input: string,
  resolvedPath: string,
  expectedKind: string,
): Promise<object> {
  let stats: ReturnType<typeof statSync>;
  try {
    stats = statSync(resolvedPath);
  } catch (err: unknown) {
    throw new CliInputError(
      `failed to read input file "${input}" (resolved: "${resolvedPath}"): ${describeError(err)}`,
      { cause: err },
    );
  }
  if (!stats.isFile()) {
    throw new CliInputError(`input path "${input}" (resolved: "${resolvedPath}") is not a file`);
  }

  let mod: unknown;
  try {
    mod = await import(pathToFileURL(resolvedPath).href);
  } catch (err: unknown) {
    rethrowKnownDomainError(err);
    throw new CliInputError(`failed to load input module "${input}": ${describeError(err)}`, {
      cause: err,
    });
  }

  if (typeof mod !== "object" || mod === null || !("default" in mod)) {
    throw new CliInputError(
      `input module "${input}" must export a default ${expectedKind} or zero-arg factory function`,
    );
  }

  const exported: unknown = Reflect.get(mod, "default");
  if (typeof exported === "function") {
    let produced: unknown;
    try {
      const rawReturn: unknown = Reflect.apply(exported, undefined, []);
      produced = await rawReturn;
    } catch (err: unknown) {
      rethrowKnownDomainError(err);
      throw new CliInputError(
        `input module "${input}" default factory failed: ${describeError(err)}`,
        { cause: err },
      );
    }
    if (!isPlainRecord(produced)) {
      throw new CliInputError(
        `input module "${input}" default factory must return a ${expectedKind} object`,
      );
    }
    return produced;
  }

  if (!isPlainRecord(exported)) {
    throw new CliInputError(
      `input module "${input}" default export must be a ${expectedKind} or zero-arg factory function`,
    );
  }
  return exported;
}

async function loadPlainObjectInput(
  input: string,
  baseDirOption: string | undefined,
  io: CliInputSourceIo,
  expectedKind: string,
): Promise<{ readonly value: object; readonly baseDir: string }> {
  if (input === "-") {
    const baseDir = baseDirOption !== undefined ? resolve(io.cwd, baseDirOption) : io.cwd;
    let raw: string;
    try {
      raw = await io.readStdin();
    } catch (err: unknown) {
      throw new CliInputError(`failed to read stdin: ${describeError(err)}`, { cause: err });
    }
    return {
      value: parseJsonObject(raw, "stdin", expectedKind),
      baseDir,
    };
  }

  const resolvedPath = resolve(io.cwd, input);
  const rawExt = extname(resolvedPath);
  const isJson = rawExt.toLowerCase() === ".json";
  if (!isJson && !MODULE_EXTENSIONS.has(rawExt)) {
    const displayExt = rawExt.length > 0 ? rawExt : "(none)";
    throw new CliInputError(
      `unsupported input file extension "${displayExt}" for "${input}" (expected .json, .js, .mjs, .cjs, .ts, or .mts)`,
    );
  }

  const baseDir =
    baseDirOption !== undefined ? resolve(io.cwd, baseDirOption) : dirname(resolvedPath);

  if (isJson) {
    let raw: string;
    try {
      raw = readFileSync(resolvedPath, "utf8");
    } catch (err: unknown) {
      throw new CliInputError(
        `failed to read input file "${input}" (resolved: "${resolvedPath}"): ${describeError(err)}`,
        { cause: err },
      );
    }
    return {
      value: parseJsonObject(raw, `"${input}"`, expectedKind),
      baseDir,
    };
  }

  return {
    value: await loadModuleObject(input, resolvedPath, expectedKind),
    baseDir,
  };
}

/**
 * Loads a `DocumentInput` (`DocumentSpec | BuiltDocument`) from stdin (`-`), a `.json` file, or
 * a native Node ESM/CJS/TS module (`.js`, `.mjs`, `.cjs`, `.ts`, `.mts`), and resolves the
 * effective `baseDir` for `BuiltDocument.assets` `assetFile` entries.
 */
export async function loadDocumentInput(
  input: string,
  baseDirOption: string | undefined,
  io: CliInputSourceIo,
): Promise<LoadedDocumentInput> {
  const loaded = await loadPlainObjectInput(
    input,
    baseDirOption,
    io,
    "DocumentSpec or BuiltDocument",
  );
  return {
    document: loaded.value,
    baseDir: loaded.baseDir,
  };
}

/**
 * Loads and validates a `StoryboardSpec` from stdin (`-`), a `.json` file, or a native Node
 * ESM/CJS/TS module (`.js`, `.mjs`, `.cjs`, `.ts`, `.mts`), resolving `baseDir` for relative
 * pre-recorded audio files and `.f10-cache/tts/`.
 */
export async function loadStoryboardInput(
  input: string,
  baseDirOption: string | undefined,
  io: CliInputSourceIo,
): Promise<LoadedStoryboardInput> {
  const loaded = await loadPlainObjectInput(input, baseDirOption, io, "StoryboardSpec");
  const storyboard = normalizeStoryboardSpec(loaded.value, { allowDuplicateBeatIds: true });
  return {
    storyboard,
    baseDir: loaded.baseDir,
  };
}
