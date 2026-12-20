/**
 * Shared CLI argument parsing primitives and `CliUsageError` used across `cli/args.ts`
 * and `cli/video.ts` with unidirectional dependencies.
 */

import { F10Error, describeError } from "../../errors.js";

export type CliFontSource =
  | { readonly kind: "file"; readonly path: string }
  | { readonly kind: "dir"; readonly path: string };

export type ParseArgsToken =
  | { readonly kind: "option"; readonly name: string; readonly value?: string }
  | { readonly kind: "positional" }
  | { readonly kind: "option-terminator" };

/**
 * Error thrown when CLI arguments, subcommands, or option combinations violate the CLI grammar.
 */
export class CliUsageError extends Error {
  override readonly name = "CliUsageError";
}

export function validateOptionalBaseDir(raw: string | undefined): string | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (raw.trim().length === 0) {
    throw new CliUsageError("--base-dir must not be empty");
  }
  return raw;
}

export function wrapParseArgsError(err: unknown): never {
  if (err instanceof CliUsageError || err instanceof F10Error) {
    throw err;
  }
  throw new CliUsageError(describeError(err), { cause: err });
}

export function extractFontSources(tokens: readonly ParseArgsToken[]): CliFontSource[] {
  const sources: CliFontSource[] = [];
  for (const token of tokens) {
    if (token.kind !== "option" || token.value === undefined) {
      continue;
    }
    if (token.name === "font") {
      sources.push({ kind: "file", path: token.value });
    } else if (token.name === "font-dir") {
      sources.push({ kind: "dir", path: token.value });
    }
  }
  return sources;
}
