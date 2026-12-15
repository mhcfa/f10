/**
 * Stable machine-readable fail-fast error codes mirroring `f10_core::ErrorCode` 1:1 in order.
 */
export const CORE_ERROR_CODES = [
  "INVALID_GEOMETRY",
  "EMPTY_FONT_DATA",
  "INVALID_FONT",
  "FONT_REGISTRY_CAPACITY_EXCEEDED",
  "INVALID_JSON",
  "EMPTY_DOCUMENT",
  "DUPLICATE_PAGE_ID",
  "CONTROL_CHARACTER",
  "INVALID_IDENTIFIER",
  "INVALID_COLOR",
  "INVALID_VALUE",
  "UNKNOWN_THEME",
  "UNKNOWN_COLOR_TOKEN",
  "UNKNOWN_FONT_ROLE",
  "UNKNOWN_FONT_FAMILY",
  "UNKNOWN_TEXT_STYLE",
  "UNKNOWN_TABLE_STYLE",
  "UNKNOWN_PAGE_REF",
  "UNKNOWN_IMAGE_ASSET",
  "INVALID_IMAGE_ASSET",
  "INVALID_BOX_SIZING",
  "INVALID_BOX_STROKE",
  "INVALID_GRID",
  "INVALID_TABLE",
  "TABLE_FILL_CONFLICT",
  "NESTED_INLINE",
  "INVALID_LINK_URL",
  "NODE_CAPACITY_EXCEEDED",
  "EMIT_BLOCKED",
  "PDF_EMIT_FAILED",
  "PPTX_EMIT_FAILED",
  "INVALID_PPTX_OPTIONS",
  "INVALID_PAGE_SELECTOR",
  "MISSING_CHART_THEME",
  "INVALID_CHART",
] as const;

/**
 * Stable machine-readable host WASM runtime lifecycle and handle disposal error codes.
 */
export const RUNTIME_ERROR_CODES = [
  "NOT_INITIALIZED",
  "INIT_IN_PROGRESS",
  "INIT_FAILED",
  "HANDLE_DISPOSED",
] as const;

/**
 * Unified list of all `f10` core (35) and host runtime (4) fail-fast error codes.
 */
export const ERROR_CODES = [...CORE_ERROR_CODES, ...RUNTIME_ERROR_CODES] as const;

export type CoreErrorCode = (typeof CORE_ERROR_CODES)[number];
export type RuntimeErrorCode = (typeof RUNTIME_ERROR_CODES)[number];
export type ErrorCode = (typeof ERROR_CODES)[number];

const CORE_ERROR_CODE_SET: ReadonlySet<string> = new Set(CORE_ERROR_CODES);
const RUNTIME_ERROR_CODE_SET: ReadonlySet<string> = new Set(RUNTIME_ERROR_CODES);
const ERROR_CODE_SET: ReadonlySet<string> = new Set(ERROR_CODES);

export interface F10ErrorOptions {
  readonly astPath?: string;
  readonly cause?: unknown;
}

/**
 * Structured fail-fast error mirroring `f10-core` and `f10-wasm` error payloads.
 *
 * Sets `astPath` as an own property iff `options?.astPath !== undefined`.
 */
export class F10Error extends Error {
  override readonly name = "F10Error";
  readonly code: ErrorCode;
  declare readonly astPath?: string;

  constructor(code: ErrorCode, message: string, options?: F10ErrorOptions) {
    super(message, options?.cause !== undefined ? { cause: options.cause } : undefined);
    this.code = code;
    if (options?.astPath !== undefined) {
      this.astPath = options.astPath;
    }
  }
}

export function isCoreErrorCode(value: unknown): value is CoreErrorCode {
  return typeof value === "string" && CORE_ERROR_CODE_SET.has(value);
}

export function isRuntimeErrorCode(value: unknown): value is RuntimeErrorCode {
  return typeof value === "string" && RUNTIME_ERROR_CODE_SET.has(value);
}

export function isErrorCode(value: unknown): value is ErrorCode {
  return typeof value === "string" && ERROR_CODE_SET.has(value);
}

export function isF10Error(value: unknown): value is F10Error {
  return value instanceof F10Error;
}

/**
 * Internal helper returning `err` directly when already an `F10Error`, or rehydrating a
 * structural `{ name: "F10Error", code, message, astPath? }` payload (e.g., from `f10-wasm`,
 * another `f10` package instance, or another JS realm) into a genuine `F10Error` preserving `cause`.
 */
export function rehydrateF10Error(err: unknown): F10Error | undefined {
  if (isF10Error(err)) {
    return err;
  }
  if (typeof err === "object" && err !== null) {
    try {
      const name: unknown = Reflect.get(err, "name");
      const code: unknown = Reflect.get(err, "code");
      if (name === "F10Error" && isErrorCode(code)) {
        const rawMessage: unknown = Reflect.get(err, "message");
        const message = typeof rawMessage === "string" && rawMessage.length > 0 ? rawMessage : code;
        const rawAstPath: unknown = Object.hasOwn(err, "astPath")
          ? Reflect.get(err, "astPath")
          : undefined;
        if (typeof rawAstPath === "string") {
          return new F10Error(code, message, { astPath: rawAstPath, cause: err });
        }
        return new F10Error(code, message, { cause: err });
      }
    } catch {
      return undefined;
    }
  }
  return undefined;
}
