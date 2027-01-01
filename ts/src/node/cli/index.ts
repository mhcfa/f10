import { resolve } from "node:path";

import type { DebugPdfOptions, DocumentSummary, MarkdownOptions } from "../../audit.js";
import { describeError, formatUnknownValue, isF10Error } from "../../errors.js";
import {
  FontSet,
  compileWithFileResolver,
  extractBuiltDocumentInput,
  resolveFontSourceEntries,
} from "../../runtime.js";
import type { CompiledDocument } from "../../runtime.js";
import { createNodeFontSourceResolver, readFontPathBytes } from "../fonts.js";
import { readImageFileBytes } from "../images.js";
import { writeOutputBytesToFile } from "../output.js";
import { initNode } from "../wasm.js";
import { findPackageRoot, formatHelp, parseCliArgs, readPackageVersion } from "./args.js";
import type {
  AgentInitCommand,
  CheckCommand,
  CheckCommandOutput,
  CheckFormat,
  GuideCommand,
  RenderCommand,
} from "./args.js";
import {
  formatCheckJson,
  formatEmitBlockedError,
  formatError,
  formatRenderStatus,
  formatSummaryText,
} from "./format.js";
import type { CheckJsonOutput } from "./format.js";
import { loadDocumentInput } from "./input.js";
import type { LoadedDocumentInput } from "./input.js";
import { initAgentSkill, renderGuide } from "./skills.js";
import { runVideoCommand } from "./video.js";
import type { PreparedCliDocument, VideoCheckFormat, VideoCheckJsonOutput } from "./video.js";

export type { CheckFormat, CheckJsonOutput, VideoCheckFormat, VideoCheckJsonOutput };

export interface CliIo {
  readonly cwd: string;
  readonly packageRoot?: string;
  readonly readStdin: () => Promise<string>;
  readonly writeStdout: (text: string) => void | Promise<void>;
  readonly writeStdoutBytes: (bytes: Uint8Array) => void | Promise<void>;
  readonly writeStderr: (text: string) => void | Promise<void>;
  readonly stderrIsTty?: boolean;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly signal?: AbortSignal;
}

/**
 * Error thrown when CLI output writing fails on disk.
 */
export class CliIoError extends Error {
  override readonly name = "CliIoError";
}

function readDefaultStdin(signal?: AbortSignal): Promise<string> {
  if (signal?.aborted === true) {
    return Promise.reject(new Error("stdin read aborted", { cause: signal.reason }));
  }
  return new Promise<string>((resolveRead, rejectRead) => {
    const chunks: Uint8Array[] = [];

    const cleanup = (): void => {
      process.stdin.off("data", onData);
      process.stdin.off("end", onEnd);
      process.stdin.off("error", onError);
      signal?.removeEventListener("abort", onAbort);
    };

    const onData = (chunk: unknown): void => {
      if (typeof chunk === "string") {
        chunks.push(Buffer.from(chunk, "utf8"));
      } else if (chunk instanceof Uint8Array) {
        chunks.push(chunk);
      }
    };

    const onEnd = (): void => {
      cleanup();
      resolveRead(Buffer.concat(chunks).toString("utf8"));
    };

    const onError = (err: Error): void => {
      cleanup();
      rejectRead(err);
    };

    const onAbort = (): void => {
      cleanup();
      process.stdin.pause();
      rejectRead(new Error("stdin read aborted", { cause: signal?.reason }));
    };

    process.stdin.on("data", onData);
    process.stdin.once("end", onEnd);
    process.stdin.once("error", onError);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

type StreamErrorPolicy = "reject" | "absorb";
type ErrorCleanupMode = "keep-pending-error" | "cleanup-all";

/** @internal */
export function writeStreamChunk(
  stream: NodeJS.WritableStream,
  chunk: string | Uint8Array,
  errorPolicy: StreamErrorPolicy,
): Promise<void> {
  return new Promise<void>((resolveWrite, rejectWrite) => {
    let settled = false;
    let writeReturned = false;
    let needsDrain = false;
    let writeDone = false;
    let drained = false;
    let closed = false;

    const wasAlreadyDestroyed = Reflect.get(stream, "destroyed") === true;

    const cleanupAll = (): void => {
      stream.off("error", onError);
      stream.off("drain", onDrain);
      stream.off("close", onClose);
    };

    const settleSuccess = (): void => {
      if (settled) {
        return;
      }
      settled = true;
      cleanupAll();
      resolveWrite();
    };

    const settleError = (err: Error, cleanupMode: ErrorCleanupMode): void => {
      if (settled) {
        return;
      }
      settled = true;
      stream.off("drain", onDrain);
      if (cleanupMode === "cleanup-all" || wasAlreadyDestroyed) {
        cleanupAll();
      }
      if (errorPolicy === "absorb") {
        resolveWrite();
      } else {
        rejectWrite(err);
      }
    };

    const maybeFinish = (): void => {
      if (writeReturned && writeDone && (!needsDrain || drained)) {
        settleSuccess();
      }
    };

    const onError = (err: Error): void => {
      stream.off("close", onClose);
      settleError(err, "cleanup-all");
    };

    const onClose = (): void => {
      cleanupAll();
      if (writeReturned) {
        settleError(new Error("stream closed before write completed"), "cleanup-all");
      } else {
        closed = true;
      }
    };

    const onDrain = (): void => {
      drained = true;
      maybeFinish();
    };

    stream.once("error", onError);
    stream.once("drain", onDrain);
    stream.once("close", onClose);

    let canContinue = true;
    try {
      canContinue = stream.write(chunk, (err) => {
        if (err !== undefined && err !== null) {
          settleError(err, "keep-pending-error");
          return;
        }
        writeDone = true;
        maybeFinish();
      });
    } catch (err: unknown) {
      settleError(
        err instanceof Error ? err : new Error(describeError(err), { cause: err }),
        "cleanup-all",
      );
      return;
    }

    writeReturned = true;
    if (!canContinue) {
      needsDrain = true;
    }
    maybeFinish();
    if (closed) {
      settleError(new Error("stream closed before write completed"), "cleanup-all");
    }
  });
}

/**
 * Creates the default Node process-backed `CliIo` adapter with backpressure-aware stream writes.
 */
export function createDefaultCliIo(signal?: AbortSignal): CliIo {
  return {
    get cwd(): string {
      return process.cwd();
    },
    get stderrIsTty(): boolean {
      const isTty: unknown = process.stderr.isTTY;
      return isTty === true;
    },
    readStdin: (): Promise<string> => readDefaultStdin(signal),
    writeStdout: (text: string): Promise<void> => writeStreamChunk(process.stdout, text, "reject"),
    writeStdoutBytes: (bytes: Uint8Array): Promise<void> =>
      writeStreamChunk(process.stdout, bytes, "reject"),
    writeStderr: (text: string): Promise<void> => writeStreamChunk(process.stderr, text, "absorb"),
    ...(signal !== undefined ? { signal } : {}),
  };
}

function buildMarkdownOptions(
  output: Extract<CheckCommandOutput, { readonly format: "layout" }>,
): MarkdownOptions | undefined {
  if (output.pages === undefined) {
    return undefined;
  }
  return { pages: output.pages };
}

function buildDebugPdfOptions(
  mode: Extract<RenderCommand["mode"], { readonly kind: "debug" }>,
): DebugPdfOptions | undefined {
  if (mode.pages === undefined) {
    return undefined;
  }
  return { pages: mode.pages };
}

/**
 * Composes `BuiltDocument.bundledLatin ?? true`, `BuiltDocument.fonts` (resolved from
 * `loaded.baseDir`), and CLI `--font <path>` entries (resolved from `cwd`) additively into one
 * `FontSet`, returning a stripped document input with `fonts`/`bundledLatin` removed so
 * `compileWithFileResolver()` / `renderVideoInput()` never trip the programmatic conflict guard.
 */
function prepareCliDocument(
  loaded: LoadedDocumentInput,
  cliFontPaths: readonly string[],
  cwd: string,
): PreparedCliDocument {
  const extracted = extractBuiltDocumentInput(loaded.document);

  const builtFontBlobs =
    extracted.fonts !== undefined
      ? resolveFontSourceEntries(
          extracted.fonts,
          createNodeFontSourceResolver(loaded.baseDir),
          "BuiltDocument.fonts",
        )
      : [];

  const cliFontBlobs: Uint8Array[] = [];
  for (const fontPath of cliFontPaths) {
    cliFontBlobs.push(...readFontPathBytes(fontPath, cwd));
  }

  initNode();
  const useBundledLatin = extracted.bundledLatin ?? true;
  const fonts = useBundledLatin ? FontSet.withBundledLatin() : new FontSet();
  try {
    for (const bytes of builtFontBlobs) {
      fonts.register(bytes);
    }
    for (const bytes of cliFontBlobs) {
      fonts.register(bytes);
    }
  } catch (err: unknown) {
    fonts.dispose();
    throw err;
  }

  const document: unknown = extracted.isBuilt
    ? extracted.assets !== undefined
      ? { spec: extracted.spec, assets: extracted.assets }
      : { spec: extracted.spec }
    : extracted.spec;

  return {
    isBuilt: extracted.isBuilt,
    document,
    spec: extracted.spec,
    assets: extracted.assets,
    fonts,
  };
}

function compilePreparedDocument(prepared: PreparedCliDocument, baseDir: string): CompiledDocument {
  initNode();
  return compileWithFileResolver(prepared.document, { fonts: prepared.fonts }, (key, filePath) =>
    readImageFileBytes(key, filePath, baseDir),
  );
}

async function runCheck(cmd: CheckCommand, io: CliIo): Promise<number> {
  const loaded = await loadDocumentInput(cmd.input, io);
  let output: string;
  let hasErrors: boolean;

  const prepared = prepareCliDocument(loaded, cmd.fontPaths, io.cwd);
  try {
    const compiled = compilePreparedDocument(prepared, loaded.baseDir);
    try {
      switch (cmd.output.format) {
        case "layout":
          output = compiled.toMarkdown("layout", buildMarkdownOptions(cmd.output));
          break;
        case "summary":
          output = formatSummaryText(compiled.summary(), compiled.diagnostics());
          break;
        case "json":
          output = formatCheckJson(compiled.summary(), compiled.diagnostics());
          break;
        default: {
          const unreachable: never = cmd.output;
          throw new Error(`unexpected check output format: ${formatUnknownValue(unreachable)}`);
        }
      }
      hasErrors = compiled.hasErrors();
    } finally {
      compiled.dispose();
    }
  } finally {
    prepared.fonts.dispose();
  }

  await io.writeStdout(output);
  return hasErrors ? 1 : 0;
}

async function runRender(cmd: RenderCommand, io: CliIo): Promise<number> {
  const loaded = await loadDocumentInput(cmd.input, io);
  let outputBytes: Uint8Array;
  let summary: DocumentSummary;

  const prepared = prepareCliDocument(loaded, cmd.fontPaths, io.cwd);
  try {
    const compiled = compilePreparedDocument(prepared, loaded.baseDir);
    try {
      switch (cmd.mode.kind) {
        case "debug":
          outputBytes = compiled.emitDebugPdf(buildDebugPdfOptions(cmd.mode));
          break;
        case "strict":
          try {
            outputBytes = compiled.emitPdf();
          } catch (err: unknown) {
            if (isF10Error(err) && err.code === "EMIT_BLOCKED") {
              await io.writeStderr(formatEmitBlockedError(err, compiled.diagnostics()));
              return 1;
            }
            throw err;
          }
          break;
        case "pptx":
          try {
            outputBytes = compiled.emitPptx(cmd.mode.pptxOptions);
          } catch (err: unknown) {
            if (isF10Error(err) && err.code === "EMIT_BLOCKED") {
              await io.writeStderr(formatEmitBlockedError(err, compiled.diagnostics()));
              return 1;
            }
            throw err;
          }
          break;
        default: {
          const unreachable: never = cmd.mode;
          throw new Error(`unexpected render mode: ${formatUnknownValue(unreachable)}`);
        }
      }
      summary = compiled.summary();
    } finally {
      compiled.dispose();
    }
  } finally {
    prepared.fonts.dispose();
  }

  const statusLine = formatRenderStatus(cmd.output, outputBytes.byteLength, summary, cmd.mode.kind);

  if (cmd.output === "-") {
    await io.writeStdoutBytes(outputBytes);
    await io.writeStderr(statusLine);
    return 0;
  }

  const resolvedOutputPath = resolve(io.cwd, cmd.output);
  try {
    writeOutputBytesToFile(resolvedOutputPath, outputBytes);
  } catch (err: unknown) {
    throw new CliIoError(
      `failed to write output file "${cmd.output}" (resolved: "${resolvedOutputPath}"): ${describeError(err)}`,
      { cause: err },
    );
  }

  await io.writeStdout(statusLine);
  return 0;
}

async function runGuide(cmd: GuideCommand, io: CliIo): Promise<number> {
  const packageRoot = io.packageRoot ?? findPackageRoot();
  const output = renderGuide(cmd.mode, packageRoot);
  await io.writeStdout(output);
  return 0;
}

async function runAgentInit(cmd: AgentInitCommand, io: CliIo): Promise<number> {
  const packageRoot = io.packageRoot ?? findPackageRoot();
  const targetDir = initAgentSkill({
    cwd: io.cwd,
    packageRoot,
    ...(cmd.dest !== undefined ? { dest: cmd.dest } : {}),
    overwrite: cmd.overwrite,
  });
  await io.writeStdout(`Initialized f10-reporting skill in ${targetDir}\n`);
  return 0;
}

/**
 * Executes the `f10` CLI with explicit `argv` (excluding `node` and script path) and injectable
 * `CliIo`, returning the strict 3-way exit code (`0`, `1`, or `2`).
 */
export async function runCli(argv: readonly string[], io?: CliIo): Promise<number> {
  const activeIo = io ?? createDefaultCliIo();

  try {
    const cmd = parseCliArgs(argv);
    switch (cmd.kind) {
      case "help":
        await activeIo.writeStdout(formatHelp(cmd.topic));
        return 0;
      case "version":
        await activeIo.writeStdout(`f10 ${readPackageVersion()}\n`);
        return 0;
      case "check":
        return await runCheck(cmd, activeIo);
      case "render":
        return await runRender(cmd, activeIo);
      case "video-check":
      case "video-render":
        return await runVideoCommand(cmd, activeIo, {
          prepareCliDocument,
          compilePreparedDocument,
        });
      case "guide":
        return await runGuide(cmd, activeIo);
      case "agent-init":
        return await runAgentInit(cmd, activeIo);
      default: {
        const unreachable: never = cmd;
        throw new Error(`unexpected parsed command: ${formatUnknownValue(unreachable)}`);
      }
    }
  } catch (err: unknown) {
    await activeIo.writeStderr(formatError(err));
    return 2;
  }
}
