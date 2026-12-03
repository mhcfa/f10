import { readFileSync, statSync } from "node:fs";
import { dirname, extname, resolve } from "node:path";
import { pathToFileURL } from "node:url";

import type { DocumentInput } from "../../built.js";
import { F10Error, rehydrateF10Error } from "../../errors.js";
import { isPlainRecord } from "../../validate.js";
import { describeError } from "./format.js";

const MODULE_EXTENSIONS: ReadonlySet<string> = new Set([".js", ".mjs", ".cjs", ".ts", ".mts"]);

export interface CliInputSourceIo {
  readonly cwd: string;
  readonly readStdin: () => Promise<string>;
}

export interface LoadedDocumentInput {
  readonly document: DocumentInput;
  readonly baseDir: string;
}

/**
 * Error thrown when a CLI input file/stdin/module cannot be read, has an unsupported extension,
 * or exports an invalid value or failing factory.
 */
export class CliInputError extends Error {
  override readonly name = "CliInputError";
}

function isDocumentObject(value: unknown): value is DocumentInput {
  if (!isPlainRecord(value)) {
    return false;
  }
  const proto: unknown = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

function parseJsonDocument(raw: string, sourceLabel: string): DocumentInput {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (err: unknown) {
    throw new F10Error("INVALID_JSON", `invalid JSON in ${sourceLabel}: ${describeError(err)}`, {
      cause: err,
    });
  }
  if (!isDocumentObject(parsed)) {
    throw new CliInputError(
      `input ${sourceLabel} must be a JSON object (DocumentSpec or BuiltDocument)`,
    );
  }
  return parsed;
}

async function loadModuleDocument(input: string, resolvedPath: string): Promise<DocumentInput> {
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
    const f10Err = rehydrateF10Error(err);
    if (f10Err !== undefined) {
      throw f10Err;
    }
    throw new CliInputError(`failed to load input module "${input}": ${describeError(err)}`, {
      cause: err,
    });
  }

  if (typeof mod !== "object" || mod === null || !("default" in mod)) {
    throw new CliInputError(
      `input module "${input}" must export a default DocumentSpec, BuiltDocument, or zero-arg factory function`,
    );
  }

  const exported: unknown = Reflect.get(mod, "default");
  if (typeof exported === "function") {
    let produced: unknown;
    try {
      const rawReturn: unknown = Reflect.apply(exported, undefined, []);
      produced = await rawReturn;
    } catch (err: unknown) {
      const f10Err = rehydrateF10Error(err);
      if (f10Err !== undefined) {
        throw f10Err;
      }
      throw new CliInputError(
        `input module "${input}" default factory failed: ${describeError(err)}`,
        { cause: err },
      );
    }
    if (!isDocumentObject(produced)) {
      throw new CliInputError(
        `input module "${input}" default factory must return a DocumentSpec or BuiltDocument object`,
      );
    }
    return produced;
  }

  if (!isDocumentObject(exported)) {
    throw new CliInputError(
      `input module "${input}" default export must be a DocumentSpec, BuiltDocument, or zero-arg factory function`,
    );
  }
  return exported;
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
  if (input === "-") {
    const baseDir = baseDirOption !== undefined ? resolve(io.cwd, baseDirOption) : io.cwd;
    let raw: string;
    try {
      raw = await io.readStdin();
    } catch (err: unknown) {
      throw new CliInputError(`failed to read stdin: ${describeError(err)}`, { cause: err });
    }
    return {
      document: parseJsonDocument(raw, "stdin"),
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
      document: parseJsonDocument(raw, `"${input}"`),
      baseDir,
    };
  }

  return {
    document: await loadModuleDocument(input, resolvedPath),
    baseDir,
  };
}
