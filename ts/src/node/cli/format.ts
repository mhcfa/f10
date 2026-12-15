import { inspect } from "node:util";

import type { DocumentSummary } from "../../audit.js";
import type { Diagnostic } from "../../diagnostics.js";
import { rehydrateF10Error } from "../../errors.js";
import type { F10Error } from "../../errors.js";

/**
 * Extracts a human-readable message from an unknown thrown value without throwing on
 * null-prototype objects or hostile getters.
 */
export function describeError(err: unknown): string {
  try {
    if (err instanceof Error && err.message.length > 0) {
      return err.message;
    }
    return String(err);
  } catch {
    try {
      return inspect(err, { depth: 1, getters: false, customInspect: false });
    } catch {
      return "[unprintable error]";
    }
  }
}

export interface CheckJsonOutput {
  readonly summary: DocumentSummary;
  readonly diagnostics: readonly Diagnostic[];
}

function normalizeInline(raw: string): string {
  return raw.replace(/\r\n|\r|\n|\t/g, " ");
}

function formatPt(value: number): string {
  if (!Number.isFinite(value)) {
    return "0";
  }
  const scaled = Math.sign(value) * Math.floor(Math.abs(value) * 10 + 0.5);
  if (!Number.isFinite(scaled) || Math.abs(scaled) > Number.MAX_SAFE_INTEGER) {
    const rounded = Math.round(value);
    return rounded === 0 ? "0" : BigInt(rounded).toString();
  }
  if (scaled === 0) {
    return "0";
  }
  const abs = Math.abs(scaled);
  const whole = Math.floor(abs / 10);
  const frac = abs % 10;
  const sign = scaled < 0 ? "-" : "";
  return frac === 0 ? `${sign}${whole}` : `${sign}${whole}.${frac}`;
}

/**
 * Formats one Pass 3 diagnostic in exact parity with `f10-core`'s canonical Markdown line format:
 * `- [<severity>] Page <n> (`<pageId>`) `<CODE>` `<astPath>` (`<label>` | in `<ancestorLabel>`): <message>`
 */
export function formatDiagnosticLine(diag: Diagnostic): string {
  let line = `- [${diag.severity}]`;
  if (diag.page !== undefined) {
    line += ` Page ${diag.page}`;
  }
  if (diag.pageId !== undefined) {
    line += ` (\`${diag.pageId}\`)`;
  }
  line += ` \`${diag.code}\``;
  if (diag.astPath !== undefined) {
    line += ` \`${diag.astPath}\``;
  }
  if (diag.label !== undefined) {
    line += ` (\`${normalizeInline(diag.label)}\`)`;
  } else if (diag.ancestorLabel !== undefined) {
    line += ` (in \`${normalizeInline(diag.ancestorLabel)}\`)`;
  }
  line += `: ${normalizeInline(diag.message)}`;
  return line;
}

/**
 * Formats `check --format json` output (`{ summary, diagnostics }`).
 */
export function formatCheckJson(
  summary: DocumentSummary,
  diagnostics: readonly Diagnostic[],
): string {
  const payload: CheckJsonOutput = { summary, diagnostics };
  return `${JSON.stringify(payload, null, 2)}\n`;
}

/**
 * Formats `check --format summary` human-readable output.
 */
export function formatSummaryText(
  summary: DocumentSummary,
  diagnostics: readonly Diagnostic[],
): string {
  const lines: string[] = [];

  const normalizedTitle = summary.title !== undefined ? normalizeInline(summary.title) : undefined;
  const title =
    normalizedTitle !== undefined && normalizedTitle.trim().length > 0
      ? normalizedTitle
      : "Document";
  const emitStatus = summary.canEmitPdf ? "ok" : "blocked";

  lines.push(`# ${title}`);
  lines.push(
    `Pages: ${summary.pageCount} | Nodes: ${summary.nodeCount} | Errors: ${summary.errorCount} | Warnings: ${summary.warningCount} | Emit PDF: ${emitStatus}`,
  );

  const codeEntries = Object.entries(summary.diagnosticsByCode).filter(
    (entry): entry is [string, number] => entry[1] !== undefined && entry[1] > 0,
  );
  if (codeEntries.length > 0) {
    lines.push(`Codes: ${codeEntries.map(([code, count]) => `${code}=${count}`).join(", ")}`);
  }

  lines.push("");
  lines.push("Pages:");
  for (const page of summary.pages) {
    const hasCustomNumber = page.pageNumber !== String(page.page);
    let pageHead = `- Page ${page.page}`;
    if (page.pageId !== undefined && hasCustomNumber) {
      pageHead += ` (\`${page.pageId}\`, number="${normalizeInline(page.pageNumber)}")`;
    } else if (page.pageId !== undefined) {
      pageHead += ` (\`${page.pageId}\`)`;
    } else if (hasCustomNumber) {
      pageHead += ` (number="${normalizeInline(page.pageNumber)}")`;
    }
    const sizeStr = `${formatPt(page.size.width)}x${formatPt(page.size.height)}pt`;
    lines.push(
      `${pageHead}: ${sizeStr} | theme=${page.theme} | nodes=${page.nodeCount} | errors=${page.errorCount} | warnings=${page.warningCount}`,
    );
  }

  if (diagnostics.length > 0) {
    lines.push("");
    lines.push("Diagnostics:");
    for (const diag of diagnostics) {
      lines.push(formatDiagnosticLine(diag));
    }
  }

  return `${lines.join("\n")}\n`;
}

export type RenderMode = "strict" | "debug" | "pptx";

/**
 * Formats `render` success status lines for strict PDF, `--debug` PDF, and PPTX modes.
 */
export function formatRenderStatus(
  outputPath: string,
  byteLength: number,
  summary: DocumentSummary,
  mode: RenderMode,
): string {
  const outputLabel = outputPath === "-" ? "stdout" : outputPath;
  switch (mode) {
    case "debug": {
      const errUnit = summary.errorCount === 1 ? "error" : "errors";
      const warnUnit = summary.warningCount === 1 ? "warning" : "warnings";
      return `Wrote debug PDF ${outputLabel} (${byteLength} bytes, ${summary.errorCount} ${errUnit}, ${summary.warningCount} ${warnUnit})\n`;
    }
    case "pptx": {
      const slideUnit = summary.pageCount === 1 ? "slide" : "slides";
      return `Wrote PPTX ${outputLabel} (${byteLength} bytes, ${summary.pageCount} ${slideUnit})\n`;
    }
    case "strict": {
      const pageUnit = summary.pageCount === 1 ? "page" : "pages";
      return `Wrote ${outputLabel} (${byteLength} bytes, ${summary.pageCount} ${pageUnit})\n`;
    }
    default: {
      const unreachable: never = mode;
      throw new Error(`unexpected render mode: ${String(unreachable)}`);
    }
  }
}

/**
 * Formats an `F10Error` or generic CLI/I/O error for stderr.
 */
export function formatError(err: unknown): string {
  const f10Err = rehydrateF10Error(err);
  if (f10Err !== undefined) {
    if (f10Err.astPath !== undefined) {
      return `error[${f10Err.code}] (${f10Err.astPath}): ${f10Err.message}\n`;
    }
    return `error[${f10Err.code}]: ${f10Err.message}\n`;
  }
  return `error: ${describeError(err)}\n`;
}

/**
 * Formats `render` `EMIT_BLOCKED` error header followed by canonical diagnostic lines.
 */
export function formatEmitBlockedError(err: F10Error, diagnostics: readonly Diagnostic[]): string {
  const lines = [formatError(err).trimEnd()];
  for (const diag of diagnostics) {
    lines.push(formatDiagnosticLine(diag));
  }
  return `${lines.join("\n")}\n`;
}
