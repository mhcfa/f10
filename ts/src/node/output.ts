import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

import { F10Error, describeError, formatUnknownValue } from "../errors.js";
import {
  assertOptionalBaseDir,
  assertPlainOptions,
  defineDataProperty,
  getOwnProperty,
} from "../validate.js";

export type OutputArtifactFormat = "pdf" | "pptx" | "png";

function formatLabel(format: OutputArtifactFormat): "PDF" | "PPTX" | "PNG" {
  switch (format) {
    case "pdf":
      return "PDF";
    case "pptx":
      return "PPTX";
    case "png":
      return "PNG";
    default: {
      const unreachable: never = format;
      throw new Error(`unexpected output artifact format: ${formatUnknownValue(unreachable)}`);
    }
  }
}

function emitFailedCode(
  format: OutputArtifactFormat,
): "PDF_EMIT_FAILED" | "PPTX_EMIT_FAILED" | "RASTER_EMIT_FAILED" {
  switch (format) {
    case "pdf":
      return "PDF_EMIT_FAILED";
    case "pptx":
      return "PPTX_EMIT_FAILED";
    case "png":
      return "RASTER_EMIT_FAILED";
    default: {
      const unreachable: never = format;
      throw new Error(`unexpected output artifact format: ${formatUnknownValue(unreachable)}`);
    }
  }
}

/**
 * Internal helper shared by `f10 render -o`, `savePdf()`, `saveDebugPdf()`, `savePptx()`, and
 * `savePng()`. Creates missing parent directories recursively and writes raw artifact bytes synchronously.
 */
export function writeOutputBytesToFile(resolvedPath: string, bytes: Uint8Array): void {
  mkdirSync(dirname(resolvedPath), { recursive: true });
  writeFileSync(resolvedPath, bytes);
}

/**
 * Internal helper validating a plain options record, reading own `baseDir` without touching
 * prototype-chain accessors, and copying remaining own enumerable keys into a fresh record.
 */
export function splitBaseDirOption<T extends object>(
  options: unknown,
  context: string,
  createEmpty: () => T,
): { readonly baseDir: string | undefined; readonly rest: T | undefined } {
  const validated = assertPlainOptions(options, context);
  if (validated === undefined) {
    return { baseDir: undefined, rest: undefined };
  }
  const baseDir = assertOptionalBaseDir(getOwnProperty(validated, "baseDir"));
  const rest = createEmpty();
  let hasRest = false;
  for (const key of Object.keys(validated)) {
    if (key === "baseDir") {
      continue;
    }
    defineDataProperty(rest, key, Reflect.get(validated, key));
    hasRest = true;
  }
  return { baseDir, rest: hasRest ? rest : undefined };
}

/**
 * Internal helper validating and resolving an output artifact path relative to
 * `baseDir ?? process.cwd()`.
 */
export function resolveOutputPath(
  outputPath: string,
  baseDir: string | undefined,
  format: OutputArtifactFormat,
): string {
  const label = formatLabel(format);
  if (typeof outputPath !== "string") {
    throw new F10Error("INVALID_VALUE", `output ${label} path must be a string`);
  }
  if (outputPath.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `output ${label} path must not be empty or whitespace-only`,
    );
  }
  const validatedBaseDir = assertOptionalBaseDir(baseDir);
  return resolve(validatedBaseDir ?? process.cwd(), outputPath);
}

/**
 * Internal helper writing buffered artifact bytes to `resolvedPath`, wrapping disk I/O failures
 * as `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, or `RASTER_EMIT_FAILED` while preserving `cause`.
 */
export function persistOutputBytes(
  outputPath: string,
  resolvedPath: string,
  bytes: Uint8Array,
  format: OutputArtifactFormat,
): void {
  try {
    writeOutputBytesToFile(resolvedPath, bytes);
  } catch (err: unknown) {
    const label = formatLabel(format);
    throw new F10Error(
      emitFailedCode(format),
      `failed to write ${label} file "${outputPath}" (resolved: "${resolvedPath}"): ${describeError(err)}`,
      { cause: err },
    );
  }
}
