/**
 * Stable machine-readable Pass 3 diagnostic codes mirroring `f10_core::DiagnosticCode` 1:1.
 */
export const CORE_DIAGNOSTIC_CODES = [
  "OVERFLOW",
  "UNBOUNDED_SIZE",
  "GRID_COLLISION",
  "GRID_OUT_OF_BOUNDS",
  "MISSING_GLYPH",
  "CHART_TOO_SMALL",
  "CHART_LABEL_COLLISION",
] as const;

export type CoreDiagnosticCode = (typeof CORE_DIAGNOSTIC_CODES)[number];

/** Open diagnostic code union permitting external preset domain diagnostics. */
export type DiagnosticCode = CoreDiagnosticCode | (string & {});

export type Severity = "error" | "warning";

/**
 * Structured Pass 3 or pre-compile preset diagnostic using 1-based physical page numbers.
 */
export interface Diagnostic {
  readonly code: DiagnosticCode;
  readonly severity: Severity;
  readonly page?: number;
  readonly pageId?: string;
  readonly nodeId?: number;
  readonly astPath?: string;
  readonly label?: string;
  readonly message: string;
}

const CORE_DIAGNOSTIC_CODE_SET: ReadonlySet<string> = new Set(CORE_DIAGNOSTIC_CODES);

export function isCoreDiagnosticCode(value: unknown): value is CoreDiagnosticCode {
  return typeof value === "string" && CORE_DIAGNOSTIC_CODE_SET.has(value);
}
