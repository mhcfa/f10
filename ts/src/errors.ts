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
  "DUPLICATE_ANCHOR",
  "UNKNOWN_ANCHOR",
  "INVALID_DIAGRAM",
  "DUPLICATE_NODE_ID",
  "RASTER_EMIT_FAILED",
  "INVALID_RASTER_OPTIONS",
  "INVALID_FRAME_STATE",
  "INVALID_CAPTION_OPTIONS",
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
 * Unified list of all `f10` core (43) and host runtime (4) fail-fast error codes.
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

function formatPrimitive(value: unknown): string | undefined {
  if (typeof value === "string") {
    return value;
  }
  if (
    value === null ||
    value === undefined ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "bigint"
  ) {
    return String(value);
  }
  if (typeof value === "symbol") {
    return Symbol.prototype.toString.call(value);
  }
  return undefined;
}

/**
 * Internal browser-safe formatter for unknown values that never throws on null-prototype objects,
 * symbols, or hostile `toString` / `Symbol.toPrimitive` / `Symbol.toStringTag` / proxy traps.
 */
export function formatUnknownValue(value: unknown): string {
  const primitive = formatPrimitive(value);
  if (primitive !== undefined) {
    return primitive;
  }

  if ((typeof value === "object" && value !== null) || typeof value === "function") {
    try {
      const toPrimitive: unknown = Reflect.get(value, Symbol.toPrimitive);
      if (typeof toPrimitive === "function") {
        const converted: unknown = Reflect.apply(toPrimitive, value, ["string"]);
        const formatted = formatPrimitive(converted);
        if (formatted !== undefined) {
          return formatted;
        }
      }
      const toStringFn: unknown = Reflect.get(value, "toString");
      if (typeof toStringFn === "function") {
        const converted: unknown = Reflect.apply(toStringFn, value, []);
        const formatted = formatPrimitive(converted);
        if (formatted !== undefined) {
          return formatted;
        }
      }
      const valueOfFn: unknown = Reflect.get(value, "valueOf");
      if (typeof valueOfFn === "function") {
        const converted: unknown = Reflect.apply(valueOfFn, value, []);
        const formatted = formatPrimitive(converted);
        if (formatted !== undefined) {
          return formatted;
        }
      }
    } catch {
      // Fall through to prototype-safe fallback below.
    }

    try {
      if (Object.getPrototypeOf(value) === null) {
        return "[Object: null prototype]";
      }
    } catch {
      return "[unprintable value]";
    }
  }

  try {
    return Object.prototype.toString.call(value);
  } catch {
    return "[unprintable value]";
  }
}

/**
 * Internal browser-safe error describer extracting `err.message` when `err` is an `Error` with a
 * non-empty string message, falling back to `formatUnknownValue(err)` without ever throwing.
 */
export function describeError(err: unknown): string {
  try {
    if (err instanceof Error && typeof err.message === "string" && err.message.length > 0) {
      return err.message;
    }
  } catch {
    // Fall through to safe unknown-value formatting below.
  }
  return formatUnknownValue(err);
}
