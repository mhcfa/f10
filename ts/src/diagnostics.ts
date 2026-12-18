/**
 * Stable machine-readable Pass 3 diagnostic codes mirroring `f10_core::DiagnosticCode` 1:1.
 */
export const DIAGNOSTIC_CODES = [
  "OVERFLOW",
  "UNBOUNDED_SIZE",
  "GRID_COLLISION",
  "GRID_OUT_OF_BOUNDS",
  "MISSING_GLYPH",
  "CHART_TOO_SMALL",
  "CHART_LABEL_COLLISION",
  "CONNECTOR_COLLISION",
] as const;

export type DiagnosticCode = (typeof DIAGNOSTIC_CODES)[number];

export type Severity = "error" | "warning";

/**
 * Structured Pass 3 layout, glyph, or chart diagnostic using 1-based physical page numbers.
 */
export interface Diagnostic {
  readonly code: DiagnosticCode;
  readonly severity: Severity;
  readonly page?: number;
  readonly pageId?: string;
  readonly nodeId?: number;
  readonly astPath?: string;
  readonly label?: string;
  readonly ancestorLabel?: string;
  readonly message: string;
}

const DIAGNOSTIC_CODE_SET: ReadonlySet<string> = new Set(DIAGNOSTIC_CODES);

export function isDiagnosticCode(value: unknown): value is DiagnosticCode {
  return typeof value === "string" && DIAGNOSTIC_CODE_SET.has(value);
}
