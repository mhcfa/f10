import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

import { F10Error } from "../errors.js";

export type OutputArtifactFormat = "pdf" | "pptx";

function formatLabel(format: OutputArtifactFormat): "PDF" | "PPTX" {
  switch (format) {
    case "pdf":
      return "PDF";
    case "pptx":
      return "PPTX";
    default: {
      const unreachable: never = format;
      throw new Error(`unexpected output artifact format: ${String(unreachable)}`);
    }
  }
}

function emitFailedCode(format: OutputArtifactFormat): "PDF_EMIT_FAILED" | "PPTX_EMIT_FAILED" {
  switch (format) {
    case "pdf":
      return "PDF_EMIT_FAILED";
    case "pptx":
      return "PPTX_EMIT_FAILED";
    default: {
      const unreachable: never = format;
      throw new Error(`unexpected output artifact format: ${String(unreachable)}`);
    }
  }
}

/**
 * Internal helper shared by `f10 render -o`, `savePdf()`, `saveDebugPdf()`, and `savePptx()`.
 * Creates missing parent directories recursively and writes raw artifact bytes synchronously.
 */
export function writeOutputBytesToFile(resolvedPath: string, bytes: Uint8Array): void {
  mkdirSync(dirname(resolvedPath), { recursive: true });
  writeFileSync(resolvedPath, bytes);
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
  if (baseDir !== undefined && typeof baseDir !== "string") {
    throw new F10Error("INVALID_VALUE", "baseDir option must be a string when provided");
  }
  return resolve(baseDir ?? process.cwd(), outputPath);
}

/**
 * Internal helper writing buffered artifact bytes to `resolvedPath`, wrapping disk I/O failures
 * as `PDF_EMIT_FAILED` or `PPTX_EMIT_FAILED` while preserving `cause`.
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
    const detail = err instanceof Error && err.message.length > 0 ? err.message : String(err);
    const label = formatLabel(format);
    throw new F10Error(
      emitFailedCode(format),
      `failed to write ${label} file "${outputPath}" (resolved: "${resolvedPath}"): ${detail}`,
      { cause: err },
    );
  }
}
