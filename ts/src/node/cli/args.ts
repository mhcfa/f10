import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import type { PageSelector, PptxOptions, WrapperDisplay } from "../../audit.js";
import { F10Error, describeError, formatUnknownValue } from "../../errors.js";
import { defineDataProperty, isPlainRecord } from "../../validate.js";
import { GUIDE_TOPICS, isGuideTopicName } from "./skills.js";
import type { GuideMode, GuideTopicName, OverwritePolicy } from "./skills.js";

export type { GuideMode, GuideTopicName, OverwritePolicy };

export type CheckFormat = "layout" | "summary" | "json";
export type HelpTopic = "main" | "check" | "render" | "guide" | "agent" | "agent-init";

export type CheckCommandOutput =
  | {
      readonly format: "layout";
      readonly pages?: readonly PageSelector[];
      readonly wrappers?: WrapperDisplay;
    }
  | { readonly format: "summary" }
  | { readonly format: "json" };

export type CliFontSource =
  | { readonly kind: "file"; readonly path: string }
  | { readonly kind: "dir"; readonly path: string };

export interface CheckCommand {
  readonly kind: "check";
  readonly input: string;
  readonly output: CheckCommandOutput;
  readonly fontSources: readonly CliFontSource[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
}

type RenderFormat = "pdf" | "pptx";

export type RenderCommandMode =
  | { readonly kind: "strict" }
  | {
      readonly kind: "debug";
      readonly pages?: readonly PageSelector[];
      readonly wrappers?: WrapperDisplay;
    }
  | {
      readonly kind: "pptx";
      readonly pptxOptions?: PptxOptions;
    };

export interface RenderCommand {
  readonly kind: "render";
  readonly input: string;
  readonly output: string;
  readonly mode: RenderCommandMode;
  readonly fontSources: readonly CliFontSource[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
}

export interface GuideCommand {
  readonly kind: "guide";
  readonly mode: GuideMode;
}

export interface AgentInitCommand {
  readonly kind: "agent-init";
  readonly dest?: string;
  readonly overwrite: OverwritePolicy;
}

export type ParsedCliCommand =
  | { readonly kind: "help"; readonly topic: HelpTopic }
  | { readonly kind: "version" }
  | CheckCommand
  | RenderCommand
  | GuideCommand
  | AgentInitCommand;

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
  f10 --help | -h [check | render | guide | agent]
  f10 --version | -V

Commands:
  check <input>             Inspect layout diagnostics, Markdown map, or summary
  render <input> -o <path>  Compile production PDF, debug X-ray PDF, or editable PPTX
  guide [topic]             Print packaged f10 authoring guide and topic references
  agent <subcommand>        Manage agent skill files (e.g. "agent init")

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
      --font-dir <dir>                 Register .ttf/.otf/.ttc/.otc files in dir (repeatable; non-recursive; resolved from cwd)
      --no-bundled-fonts               Disable preloaded bundled Latin fonts
      --base-dir <dir>                 Base directory for BuiltDocument assetFile paths
  -h, --help                           Show check help
`;

const RENDER_HELP = `Usage:
  f10 render <input> -o <path> [options]

Compile a DocumentSpec JSON file, UTF-8 JSON on stdin ("-"), or JS/TS module
(.js, .mjs, .cjs, .ts, .mts) into a deterministic PDF 1.7 or PPTX file, or stdout ("-").

Options:
  -o, --output <path>                  Output file path, or "-" for stdout (required)
  -f, --format <pdf|pptx>              Output format (default: pptx if -o ends with .pptx, else pdf)
      --font-map <from=to>             Map source font family to PowerPoint typeface (repeatable; pptx only)
      --debug                          Emit permissive X-ray debug PDF even with Pass 3 errors (pdf only)
  -p, --page <selector>                Filter page (repeatable; --debug only)
      --wrappers <collapsed|expanded>  Wrapper box display (--debug only; default: collapsed)
      --font <path>                    Register extra font file (repeatable; resolved from cwd)
      --font-dir <dir>                 Register .ttf/.otf/.ttc/.otc files in dir (repeatable; non-recursive; resolved from cwd)
      --no-bundled-fonts               Disable preloaded bundled Latin fonts
      --base-dir <dir>                 Base directory for BuiltDocument assetFile paths
  -h, --help                           Show render help
`;

const GUIDE_TOPIC_PAD = Math.max(...GUIDE_TOPICS.map((entry) => entry.name.length));
const GUIDE_HELP_TOPICS = GUIDE_TOPICS.map(
  (entry) => `  ${entry.name.padEnd(GUIDE_TOPIC_PAD)}  ${entry.summary}`,
).join("\n");

const GUIDE_HELP = `Usage:
  f10 guide [--list] [--all] [topic] [options]

Print the packaged f10-reporting authoring skill (SKILL.md) or a topic reference.

Topics:
${GUIDE_HELP_TOPICS}

Options:
      --list  List available guide topics and summaries
      --all   Print SKILL.md followed by all reference guides (same as "guide all")
  -h, --help  Show guide help
`;

const AGENT_HELP = `Usage:
  f10 agent <subcommand> [options]

Subcommands:
  init  Copy the packaged f10-reporting skill into .agents/skills/f10-reporting

Options:
  -h, --help  Show agent help

Run "f10 agent <subcommand> --help" for subcommand-specific options.
`;

const AGENT_INIT_HELP = `Usage:
  f10 agent init [options]

Copy the packaged f10-reporting skill directory into <dest>/.agents/skills/f10-reporting.

Options:
      --dest <dir>  Target project directory (default: current working directory)
  -f, --force       Replace an existing target directory, file, or symlink
  -h, --help        Show agent init help
`;

export function formatHelp(topic: HelpTopic): string {
  switch (topic) {
    case "main":
      return MAIN_HELP;
    case "check":
      return CHECK_HELP;
    case "render":
      return RENDER_HELP;
    case "guide":
      return GUIDE_HELP;
    case "agent":
      return AGENT_HELP;
    case "agent-init":
      return AGENT_INIT_HELP;
    default: {
      const unreachable: never = topic;
      throw new CliUsageError(`unexpected help topic: ${formatUnknownValue(unreachable)}`);
    }
  }
}

/**
 * Walks up from `startUrl` (defaulting to `import.meta.url`) to locate the nearest directory
 * containing a `package.json` with `name === "f10-engine"`.
 */
export function findPackageRoot(startUrl: string = import.meta.url): string {
  let dir = dirname(fileURLToPath(startUrl));

  while (true) {
    const candidate = join(dir, "package.json");
    const stats = statSync(candidate, { throwIfNoEntry: false });
    if (stats?.isFile() === true) {
      const raw = readFileSync(candidate, "utf8");
      const parsed: unknown = JSON.parse(raw);
      if (isPlainRecord(parsed) && Reflect.get(parsed, "name") === "f10-engine") {
        return dir;
      }
    }

    const parent = dirname(dir);
    if (parent === dir) {
      break;
    }
    dir = parent;
  }

  throw new Error('unable to locate package.json for "f10-engine"');
}

/**
 * Reads `version` from the nearest `package.json` with `name === "f10-engine"` resolved via
 * `findPackageRoot(startUrl)`.
 */
export function readPackageVersion(startUrl: string = import.meta.url): string {
  const packageRoot = findPackageRoot(startUrl);
  const raw = readFileSync(join(packageRoot, "package.json"), "utf8");
  const parsed: unknown = JSON.parse(raw);
  if (isPlainRecord(parsed)) {
    const version: unknown = Reflect.get(parsed, "version");
    if (typeof version === "string" && version.length > 0) {
      return version;
    }
  }
  throw new Error('unable to read version from package.json for "f10-engine"');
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

type ParseArgsToken =
  | { readonly kind: "option"; readonly name: string; readonly value?: string }
  | { readonly kind: "positional" }
  | { readonly kind: "option-terminator" };

function extractFontSources(tokens: readonly ParseArgsToken[]): CliFontSource[] {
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

function runCheckParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        format: { type: "string", short: "f" },
        page: { type: "string", short: "p", multiple: true },
        wrappers: { type: "string" },
        font: { type: "string", multiple: true },
        "font-dir": { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
      tokens: true,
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

  const fontSources = extractFontSources(parsed.tokens);
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);

  return {
    kind: "check",
    input,
    output,
    fontSources,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
  };
}

function parseRenderFormat(raw: string | undefined, outputPath: string): RenderFormat {
  if (raw === undefined) {
    return outputPath.toLowerCase().endsWith(".pptx") ? "pptx" : "pdf";
  }
  if (raw === "pdf" || raw === "pptx") {
    return raw;
  }
  throw new CliUsageError(`invalid --format "${raw}" (expected "pdf" or "pptx")`);
}

function parseFontMapEntries(rawEntries: readonly string[]): Readonly<Record<string, string>> {
  const fontMap: Record<string, string> = {};
  for (const entry of rawEntries) {
    const eqIndex = entry.indexOf("=");
    if (eqIndex === -1) {
      throw new CliUsageError(`invalid --font-map "${entry}" (expected "<from>=<to>")`);
    }
    const from = entry.slice(0, eqIndex);
    const to = entry.slice(eqIndex + 1);
    if (from.trim().length === 0) {
      throw new CliUsageError(
        `invalid --font-map "${entry}": source font family must not be empty or whitespace-only`,
      );
    }
    if (to.trim().length === 0) {
      throw new CliUsageError(
        `invalid --font-map "${entry}": target typeface must not be empty or whitespace-only`,
      );
    }
    if (Object.hasOwn(fontMap, from)) {
      throw new CliUsageError(`duplicate --font-map source font family "${from}"`);
    }
    defineDataProperty(fontMap, from, to);
  }
  return fontMap;
}

function runRenderParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        output: { type: "string", short: "o" },
        format: { type: "string", short: "f" },
        "font-map": { type: "string", multiple: true },
        debug: { type: "boolean" },
        page: { type: "string", short: "p", multiple: true },
        wrappers: { type: "string" },
        font: { type: "string", multiple: true },
        "font-dir": { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
      tokens: true,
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

  const format = parseRenderFormat(parsed.values.format, rawOutput);
  const isDebug = parsed.values.debug === true;
  const rawPages = parsed.values.page;
  const rawWrappers = parsed.values.wrappers;
  const rawFontMaps = parsed.values["font-map"];

  let mode: RenderCommandMode;
  if (format === "pptx") {
    if (isDebug) {
      throw new CliUsageError("--debug is only supported with PDF output (not PPTX output)");
    }
    if (rawPages !== undefined && rawPages.length > 0) {
      throw new CliUsageError("--page is only supported with --debug PDF output (not PPTX output)");
    }
    if (rawWrappers !== undefined) {
      throw new CliUsageError(
        "--wrappers is only supported with --debug PDF output (not PPTX output)",
      );
    }
    if (rawFontMaps !== undefined && rawFontMaps.length > 0) {
      const fontMap = parseFontMapEntries(rawFontMaps);
      mode = { kind: "pptx", pptxOptions: { fontMap } };
    } else {
      mode = { kind: "pptx" };
    }
  } else {
    if (rawFontMaps !== undefined && rawFontMaps.length > 0) {
      throw new CliUsageError(
        "--font-map is only supported with PPTX output (--format pptx or .pptx output path)",
      );
    }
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
  }

  const fontSources = extractFontSources(parsed.tokens);
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);

  return {
    kind: "render",
    input,
    output: rawOutput,
    mode,
    fontSources,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
  };
}

function runGuideParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        list: { type: "boolean" },
        all: { type: "boolean" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseGuideArgs(args: readonly string[]): ParsedCliCommand {
  const parsed = runGuideParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "guide" };
  }

  const hasList = parsed.values.list === true;
  const hasAll = parsed.values.all === true;

  if (hasList && hasAll) {
    throw new CliUsageError("cannot combine --list and --all");
  }
  if (parsed.positionals.length > 1) {
    throw new CliUsageError(`unexpected extra positional argument "${parsed.positionals[1]}"`);
  }

  const rawTopic = parsed.positionals[0];
  if (hasList) {
    if (rawTopic !== undefined) {
      throw new CliUsageError(`cannot combine --list with topic argument "${rawTopic}"`);
    }
    return { kind: "guide", mode: { kind: "list" } };
  }
  if (hasAll) {
    if (rawTopic !== undefined) {
      throw new CliUsageError(`cannot combine --all with topic argument "${rawTopic}"`);
    }
    return { kind: "guide", mode: { kind: "all" } };
  }
  if (rawTopic === undefined) {
    return { kind: "guide", mode: { kind: "overview" } };
  }
  if (!isGuideTopicName(rawTopic)) {
    const valid = GUIDE_TOPICS.map((entry) => entry.name).join(", ");
    throw new CliUsageError(`unknown guide topic "${rawTopic}" (expected ${valid})`);
  }
  return { kind: "guide", mode: { kind: "topic", topic: rawTopic } };
}

function runAgentInitParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        dest: { type: "string" },
        force: { type: "boolean", short: "f" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseAgentInitArgs(args: readonly string[]): ParsedCliCommand {
  const parsed = runAgentInitParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "agent-init" };
  }
  if (parsed.positionals.length > 0) {
    throw new CliUsageError(`unexpected positional argument "${parsed.positionals[0]}"`);
  }

  const rawDest = parsed.values.dest;
  if (rawDest !== undefined && rawDest.trim().length === 0) {
    throw new CliUsageError("--dest must not be empty");
  }

  const overwrite: OverwritePolicy = parsed.values.force === true ? "replace" : "error";
  return {
    kind: "agent-init",
    ...(rawDest !== undefined ? { dest: rawDest } : {}),
    overwrite,
  };
}

function runAgentTopParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseAgentArgs(args: readonly string[]): ParsedCliCommand {
  if (args.length === 0) {
    return { kind: "help", topic: "agent" };
  }
  if (args[0] === "init") {
    return parseAgentInitArgs(args.slice(1));
  }

  const parsed = runAgentTopParseArgs(args);
  if (parsed.values.help === true) {
    if (parsed.positionals.length === 0) {
      return { kind: "help", topic: "agent" };
    }
    if (parsed.positionals.length > 1) {
      throw new CliUsageError(`unexpected extra argument "${parsed.positionals[1]}"`);
    }
    const sub = parsed.positionals[0];
    if (sub === "init") {
      return { kind: "help", topic: "agent-init" };
    }
    throw new CliUsageError(
      `unknown agent subcommand "${formatUnknownValue(sub)}" (expected "init")`,
    );
  }

  const unknownSub = parsed.positionals[0];
  if (unknownSub !== undefined) {
    throw new CliUsageError(`unknown agent subcommand "${unknownSub}" (expected "init")`);
  }
  throw new CliUsageError('missing agent subcommand (expected "init")');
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
    if (topic === "check" || topic === "render" || topic === "guide" || topic === "agent") {
      return { kind: "help", topic };
    }
    throw new CliUsageError(
      `unknown command "${formatUnknownValue(topic)}" (expected "check", "render", "guide", or "agent")`,
    );
  }

  if (hasVersion) {
    if (parsed.positionals.length > 0) {
      throw new CliUsageError(`unexpected argument "${parsed.positionals[0]}" with --version`);
    }
    return { kind: "version" };
  }

  const unknownCmd = parsed.positionals[0];
  if (unknownCmd !== undefined) {
    throw new CliUsageError(
      `unknown command "${unknownCmd}" (expected "check", "render", "guide", or "agent")`,
    );
  }
  throw new CliUsageError('missing command (expected "check", "render", "guide", or "agent")');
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
  if (head === "guide") {
    return parseGuideArgs(argv.slice(1));
  }
  if (head === "agent") {
    return parseAgentArgs(argv.slice(1));
  }
  return parseTopLevelArgs(argv);
}
