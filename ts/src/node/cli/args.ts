import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import type { PageSelector, WrapperDisplay } from "../../audit.js";
import { F10Error } from "../../errors.js";
import { isPlainRecord } from "../../validate.js";
import { describeError } from "./format.js";

export type CheckFormat = "layout" | "summary" | "json";
export type HelpTopic = "main" | "check" | "render";

export type CheckCommandOutput =
  | {
      readonly format: "layout";
      readonly pages?: readonly PageSelector[];
      readonly wrappers?: WrapperDisplay;
    }
  | { readonly format: "summary" }
  | { readonly format: "json" };

export interface CheckCommand {
  readonly kind: "check";
  readonly input: string;
  readonly output: CheckCommandOutput;
  readonly fonts: readonly string[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
}

export type RenderCommandMode =
  | { readonly kind: "strict" }
  | {
      readonly kind: "debug";
      readonly pages?: readonly PageSelector[];
      readonly wrappers?: WrapperDisplay;
    };

export interface RenderCommand {
  readonly kind: "render";
  readonly input: string;
  readonly output: string;
  readonly mode: RenderCommandMode;
  readonly fonts: readonly string[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
}

export type ParsedCliCommand =
  | { readonly kind: "help"; readonly topic: HelpTopic }
  | { readonly kind: "version" }
  | CheckCommand
  | RenderCommand;

const ASCII_DIGITS_RE = /^[0-9]+$/;
const MAX_U32 = 0xffff_ffffn;

/**
 * Error thrown when CLI arguments, subcommands, or option combinations violate the CLI grammar.
 */
export class CliUsageError extends Error {
  override readonly name = "CliUsageError";
}

const MAIN_HELP = `Usage:
  f10 <command> [options]
  f10 --help | -h [check | render]
  f10 --version | -V

Commands:
  check <input>             Inspect layout diagnostics, Markdown map, or summary
  render <input> -o <path>  Compile production or debug X-ray PDF

Global options:
  -h, --help                Show help (optionally for a command)
  -V, --version             Show f10 version

Run "f10 <command> --help" for command-specific options.
`;

const CHECK_HELP = `Usage:
  f10 check <input> [options]

Inspect a DocumentSpec JSON file, UTF-8 JSON on stdin ("-"), or JS/TS module
(.js, .mjs, .cjs, .ts, .mts) exporting default DocumentSpec/BuiltDocument or factory.

Options:
  -f, --format <layout|summary|json>   Output format (default: layout)
  -p, --page <selector>                Filter page (repeatable; layout only; 1-based number, Page.id, or #<id>)
      --wrappers <collapsed|expanded>  Wrapper box display (layout only; default: collapsed)
      --font <path>                    Register extra font file (repeatable; resolved from cwd)
      --no-bundled-fonts               Disable preloaded bundled Latin fonts
      --base-dir <dir>                 Base directory for BuiltDocument assetFile paths
  -h, --help                           Show check help
`;

const RENDER_HELP = `Usage:
  f10 render <input> -o <path> [options]

Compile a DocumentSpec JSON file, UTF-8 JSON on stdin ("-"), or JS/TS module
(.js, .mjs, .cjs, .ts, .mts) into a deterministic PDF 1.7 file or stdout ("-").

Options:
  -o, --output <path>                  Output PDF file path, or "-" for stdout (required)
      --debug                          Emit permissive X-ray debug PDF even with Pass 3 errors
  -p, --page <selector>                Filter page (repeatable; --debug only)
      --wrappers <collapsed|expanded>  Wrapper box display (--debug only; default: collapsed)
      --font <path>                    Register extra font file (repeatable; resolved from cwd)
      --no-bundled-fonts               Disable preloaded bundled Latin fonts
      --base-dir <dir>                 Base directory for BuiltDocument assetFile paths
  -h, --help                           Show render help
`;

export function formatHelp(topic: HelpTopic): string {
  switch (topic) {
    case "main":
      return MAIN_HELP;
    case "check":
      return CHECK_HELP;
    case "render":
      return RENDER_HELP;
    default: {
      const unreachable: never = topic;
      throw new CliUsageError(`unexpected help topic: ${String(unreachable)}`);
    }
  }
}

/**
 * Walks up from `startUrl` (defaulting to `import.meta.url`) to locate the nearest `package.json`
 * with `name === "f10"` and returns its `version` string.
 */
export function readPackageVersion(startUrl: string = import.meta.url): string {
  let dir = dirname(fileURLToPath(startUrl));

  while (true) {
    const candidate = join(dir, "package.json");
    const stats = statSync(candidate, { throwIfNoEntry: false });
    if (stats?.isFile() === true) {
      const raw = readFileSync(candidate, "utf8");
      const parsed: unknown = JSON.parse(raw);
      if (isPlainRecord(parsed) && Reflect.get(parsed, "name") === "f10") {
        const version: unknown = Reflect.get(parsed, "version");
        if (typeof version === "string" && version.length > 0) {
          return version;
        }
      }
    }

    const parent = dirname(dir);
    if (parent === dir) {
      break;
    }
    dir = parent;
  }

  throw new Error('unable to locate package.json for "f10"');
}

/**
 * Parses a CLI `--page` selector string unambiguously into a 1-based numeric or string `PageSelector`:
 * - Leading `#` strips `#` and forces a string `Page.id` selector (allowing numeric IDs like `#1`).
 * - Bare ASCII digits `/^[0-9]+$/` parse as a 1-based `u32` number (`1..=4294967295`); `0` or values
 *   above `4294967295` fail fast with `F10Error("INVALID_PAGE_SELECTOR")`.
 * - All other strings (including `""`) pass verbatim as string `Page.id` selectors for `f10-core`.
 */
export function parsePageSelector(raw: string): PageSelector {
  if (raw.startsWith("#")) {
    return raw.slice(1);
  }
  if (ASCII_DIGITS_RE.test(raw)) {
    const parsed = BigInt(raw);
    if (parsed < 1n || parsed > MAX_U32) {
      throw new F10Error(
        "INVALID_PAGE_SELECTOR",
        `invalid page selector \`${raw}\`: page number must be an integer between 1 and 4294967295`,
      );
    }
    return Number(parsed);
  }
  return raw;
}

function parseCheckFormat(raw: string | undefined): CheckFormat {
  if (raw === undefined) {
    return "layout";
  }
  if (raw === "layout" || raw === "summary" || raw === "json") {
    return raw;
  }
  throw new CliUsageError(`invalid --format "${raw}" (expected "layout", "summary", or "json")`);
}

function parseWrapperDisplay(raw: string): WrapperDisplay {
  if (raw === "collapsed" || raw === "expanded") {
    return raw;
  }
  throw new CliUsageError(`invalid --wrappers "${raw}" (expected "collapsed" or "expanded")`);
}

function requireSingleInput(positionals: readonly string[], command: "check" | "render"): string {
  const first = positionals[0];
  if (first === undefined) {
    throw new CliUsageError(`${command} requires an <input> file path or "-" for stdin`);
  }
  if (positionals.length > 1) {
    throw new CliUsageError(`unexpected extra positional argument "${positionals[1]}"`);
  }
  if (first.trim().length === 0) {
    throw new CliUsageError("<input> path must not be empty");
  }
  return first;
}

function validateOptionalBaseDir(raw: string | undefined): string | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (raw.trim().length === 0) {
    throw new CliUsageError("--base-dir must not be empty");
  }
  return raw;
}

function wrapParseArgsError(err: unknown): never {
  if (err instanceof CliUsageError || err instanceof F10Error) {
    throw err;
  }
  throw new CliUsageError(describeError(err), { cause: err });
}

function runCheckParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        format: { type: "string", short: "f" },
        page: { type: "string", short: "p", multiple: true },
        wrappers: { type: "string" },
        font: { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseCheckArgs(args: readonly string[]): ParsedCliCommand {
  const parsed = runCheckParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "check" };
  }

  const input = requireSingleInput(parsed.positionals, "check");
  const format = parseCheckFormat(parsed.values.format);
  const rawPages = parsed.values.page;
  const rawWrappers = parsed.values.wrappers;

  let output: CheckCommandOutput;
  if (format === "layout") {
    const pages = rawPages !== undefined ? rawPages.map(parsePageSelector) : undefined;
    const wrappers = rawWrappers !== undefined ? parseWrapperDisplay(rawWrappers) : undefined;
    output = {
      format: "layout",
      ...(pages !== undefined ? { pages } : {}),
      ...(wrappers !== undefined ? { wrappers } : {}),
    };
  } else {
    if (rawPages !== undefined && rawPages.length > 0) {
      throw new CliUsageError(`--page is only supported with --format layout (got "${format}")`);
    }
    if (rawWrappers !== undefined) {
      throw new CliUsageError(
        `--wrappers is only supported with --format layout (got "${format}")`,
      );
    }
    output = { format };
  }

  const fonts = parsed.values.font ?? [];
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);

  return {
    kind: "check",
    input,
    output,
    fonts,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
  };
}

function runRenderParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        output: { type: "string", short: "o" },
        debug: { type: "boolean" },
        page: { type: "string", short: "p", multiple: true },
        wrappers: { type: "string" },
        font: { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseRenderArgs(args: readonly string[]): ParsedCliCommand {
  const parsed = runRenderParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "render" };
  }

  const input = requireSingleInput(parsed.positionals, "render");
  const rawOutput = parsed.values.output;
  if (rawOutput === undefined) {
    throw new CliUsageError('render requires -o, --output <path> (or "-" for stdout)');
  }
  if (rawOutput.trim().length === 0) {
    throw new CliUsageError("--output path must not be empty");
  }

  const isDebug = parsed.values.debug === true;
  const rawPages = parsed.values.page;
  const rawWrappers = parsed.values.wrappers;

  let mode: RenderCommandMode;
  if (isDebug) {
    const pages = rawPages !== undefined ? rawPages.map(parsePageSelector) : undefined;
    const wrappers = rawWrappers !== undefined ? parseWrapperDisplay(rawWrappers) : undefined;
    mode = {
      kind: "debug",
      ...(pages !== undefined ? { pages } : {}),
      ...(wrappers !== undefined ? { wrappers } : {}),
    };
  } else {
    if (rawPages !== undefined && rawPages.length > 0) {
      throw new CliUsageError("--page is only supported when --debug is set");
    }
    if (rawWrappers !== undefined) {
      throw new CliUsageError("--wrappers is only supported when --debug is set");
    }
    mode = { kind: "strict" };
  }

  const fonts = parsed.values.font ?? [];
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);

  return {
    kind: "render",
    input,
    output: rawOutput,
    mode,
    fonts,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
  };
}

function runTopLevelParseArgs(argv: readonly string[]) {
  try {
    return parseArgs({
      args: [...argv],
      options: {
        help: { type: "boolean", short: "h" },
        version: { type: "boolean", short: "V" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseTopLevelArgs(argv: readonly string[]): ParsedCliCommand {
  const parsed = runTopLevelParseArgs(argv);
  const hasHelp = parsed.values.help === true;
  const hasVersion = parsed.values.version === true;

  if (hasHelp && hasVersion) {
    throw new CliUsageError("cannot combine --help and --version");
  }

  if (hasHelp) {
    if (parsed.positionals.length === 0) {
      return { kind: "help", topic: "main" };
    }
    if (parsed.positionals.length > 1) {
      throw new CliUsageError(`unexpected extra argument "${parsed.positionals[1]}"`);
    }
    const topic = parsed.positionals[0];
    if (topic === "check" || topic === "render") {
      return { kind: "help", topic };
    }
    throw new CliUsageError(`unknown command "${String(topic)}" (expected "check" or "render")`);
  }

  if (hasVersion) {
    if (parsed.positionals.length > 0) {
      throw new CliUsageError(`unexpected argument "${parsed.positionals[0]}" with --version`);
    }
    return { kind: "version" };
  }

  const unknownCmd = parsed.positionals[0];
  if (unknownCmd !== undefined) {
    throw new CliUsageError(`unknown command "${unknownCmd}" (expected "check" or "render")`);
  }
  throw new CliUsageError('missing command (expected "check" or "render")');
}

/**
 * Parses CLI `argv` (excluding node and script path) into a discriminated command DTO.
 */
export function parseCliArgs(argv: readonly string[]): ParsedCliCommand {
  if (argv.length === 0) {
    return { kind: "help", topic: "main" };
  }

  const head = argv[0];
  if (head === "check") {
    return parseCheckArgs(argv.slice(1));
  }
  if (head === "render") {
    return parseRenderArgs(argv.slice(1));
  }
  return parseTopLevelArgs(argv);
}
