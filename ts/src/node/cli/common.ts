/**
 * Shared CLI argument parsing primitives and `CliUsageError` used across `cli/args.ts`
 * and `cli/video.ts` with unidirectional dependencies.
 */

import { F10Error, describeError } from "../../errors.js";

/**
 * Error thrown when CLI arguments, subcommands, or option combinations violate the CLI grammar.
 */
export class CliUsageError extends Error {
  override readonly name = "CliUsageError";
}

export function wrapParseArgsError(err: unknown): never {
  if (err instanceof CliUsageError || err instanceof F10Error) {
    throw err;
  }
  throw new CliUsageError(describeError(err), { cause: err });
}
