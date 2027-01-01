import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

import { describe, expect, it } from "vitest";

import type {
  ChartTarget,
  ChartTargetEntry,
  DebugPdfOptions,
  DocumentSummary,
  DocumentTargets,
  FontAxisInfo,
  FontFaceInfo,
  MarkdownOptions,
  PageSummary,
  PptxOptions,
  RasterFrame,
  RasterOptions,
  RasterSize,
} from "../src/audit.js";
import type { FrameState, PixelSize, SpotlightSpec, TransitionSpec } from "../src/video/runtime.js";
import { assetBytes, assetFile, builtDocument, fontDir, isBuiltDocument } from "../src/built.js";
import type { DocumentInput, FontSource } from "../src/built.js";
import { decodeDocumentTargets } from "../src/decode.js";
import { DIAGNOSTIC_CODES, isDiagnosticCode } from "../src/diagnostics.js";
import type { Diagnostic } from "../src/diagnostics.js";
import {
  CORE_ERROR_CODES,
  ERROR_CODES,
  F10Error,
  RUNTIME_ERROR_CODES,
  describeError,
  formatUnknownValue,
  isCoreErrorCode,
  isErrorCode,
  isF10Error,
  isRuntimeErrorCode,
  rehydrateF10Error,
} from "../src/errors.js";
import type { DocumentSpec } from "../src/spec.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

const RUST_CHAR_LITERAL_RE =
  /^'(?:[^'\\\r\n]|\\(?:['"\\nrt0]|x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}))'/;

function isRustIdentChar(ch: string | undefined): boolean {
  return ch !== undefined && /[A-Za-z0-9_]/.test(ch);
}

/**
 * Matches a Rust raw string literal (`r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`) starting at
 * `index`. Returns the index immediately after the closing quote + hashes, or `-1` if no raw
 * string starts here.
 */
function matchRustRawStringEnd(source: string, index: number): number {
  let cursor = index;
  if ((source[cursor] === "b" || source[cursor] === "c") && source[cursor + 1] === "r") {
    if (isRustIdentChar(source[cursor - 1])) {
      return -1;
    }
    cursor += 2;
  } else if (source[cursor] === "r") {
    if (isRustIdentChar(source[cursor - 1])) {
      return -1;
    }
    cursor += 1;
  } else {
    return -1;
  }

  let hashes = 0;
  while (source[cursor] === "#") {
    hashes += 1;
    cursor += 1;
  }
  if (source[cursor] !== '"') {
    return -1;
  }
  cursor += 1;

  const closing = `"${"#".repeat(hashes)}`;
  const endIdx = source.indexOf(closing, cursor);
  if (endIdx === -1) {
    throw new Error(`unterminated Rust raw string literal at offset ${index}`);
  }
  return endIdx + closing.length;
}

/**
 * Matches a standard double-quoted Rust string literal starting at `index` (`source[index] === '"'`),
 * returning the index immediately after the closing quote.
 */
function matchRustStringEnd(source: string, index: number): number {
  let cursor = index + 1;
  while (cursor < source.length) {
    const ch = source[cursor];
    if (ch === "\\") {
      cursor += 2;
      continue;
    }
    if (ch === '"') {
      return cursor + 1;
    }
    cursor += 1;
  }
  throw new Error(`unterminated Rust string literal at offset ${index}`);
}

/**
 * Strips `//` line comments and nested `/* ... *\/` block comments outside Rust string and char
 * literals so comment text cannot desynchronize brace or arm parsing.
 */
function stripRustComments(source: string): string {
  let out = "";
  let i = 0;
  while (i < source.length) {
    const rawEnd = matchRustRawStringEnd(source, i);
    if (rawEnd !== -1) {
      out += source.slice(i, rawEnd);
      i = rawEnd;
      continue;
    }
    const ch = source[i];
    if (ch === '"') {
      const end = matchRustStringEnd(source, i);
      out += source.slice(i, end);
      i = end;
      continue;
    }
    if (ch === "'") {
      const charMatch = RUST_CHAR_LITERAL_RE.exec(source.slice(i));
      if (charMatch !== null) {
        out += charMatch[0];
        i += charMatch[0].length;
        continue;
      }
    }
    if (ch === "/" && source[i + 1] === "/") {
      i += 2;
      while (i < source.length && source[i] !== "\n") {
        i += 1;
      }
      continue;
    }
    if (ch === "/" && source[i + 1] === "*") {
      let depth = 1;
      i += 2;
      while (i < source.length && depth > 0) {
        if (source[i] === "/" && source[i + 1] === "*") {
          depth += 1;
          i += 2;
        } else if (source[i] === "*" && source[i + 1] === "/") {
          depth -= 1;
          i += 2;
        } else {
          i += 1;
        }
      }
      if (depth !== 0) {
        throw new Error("unterminated Rust block comment");
      }
      out += " ";
      continue;
    }
    out += ch ?? "";
    i += 1;
  }
  return out;
}

/**
 * Replaces the interiors of Rust string, raw-string, and char literals with spaces while
 * preserving exact UTF-16 code-unit offsets so regex header scans (`pub enum`, `impl`, `as_str`)
 * never match tokens inside literals.
 */
function maskRustLiteralInteriors(source: string): string {
  let out = "";
  let i = 0;
  while (i < source.length) {
    const rawEnd = matchRustRawStringEnd(source, i);
    if (rawEnd !== -1) {
      const openQuote = source.indexOf('"', i);
      const prefixLen = source[i] === "b" || source[i] === "c" ? 2 : 1;
      const hashes = openQuote - i - prefixLen;
      const closeQuote = rawEnd - hashes - 1;
      out +=
        source.slice(i, openQuote + 1) +
        " ".repeat(closeQuote - (openQuote + 1)) +
        source.slice(closeQuote, rawEnd);
      i = rawEnd;
      continue;
    }
    const ch = source[i];
    if (ch === '"') {
      const end = matchRustStringEnd(source, i);
      out += `"${" ".repeat(end - i - 2)}"`;
      i = end;
      continue;
    }
    if (ch === "'") {
      const charMatch = RUST_CHAR_LITERAL_RE.exec(source.slice(i));
      if (charMatch !== null) {
        const len = charMatch[0].length;
        out += `'${" ".repeat(len - 2)}'`;
        i += len;
        continue;
      }
    }
    out += ch ?? "";
    i += 1;
  }
  return out;
}

/**
 * Finds the matching `}` for an opening `{` at `openBraceIdx` in comment-stripped Rust source,
 * skipping over string, raw-string, and char literals.
 */
function findMatchingBrace(source: string, openBraceIdx: number): number {
  if (source[openBraceIdx] !== "{") {
    throw new Error(`expected '{' at offset ${openBraceIdx}`);
  }
  let depth = 1;
  let i = openBraceIdx + 1;
  while (i < source.length) {
    const rawEnd = matchRustRawStringEnd(source, i);
    if (rawEnd !== -1) {
      i = rawEnd;
      continue;
    }
    const ch = source[i];
    if (ch === '"') {
      i = matchRustStringEnd(source, i);
      continue;
    }
    if (ch === "'") {
      const charMatch = RUST_CHAR_LITERAL_RE.exec(source.slice(i));
      if (charMatch !== null) {
        i += charMatch[0].length;
        continue;
      }
    }
    if (ch === "{") {
      depth += 1;
    } else if (ch === "}") {
      depth -= 1;
      if (depth === 0) {
        return i;
      }
    }
    i += 1;
  }
  throw new Error(`unmatched '{' starting at offset ${openBraceIdx}`);
}

function splitTopLevelCommas(body: string): string[] {
  const parts: string[] = [];
  let start = 0;
  let braceDepth = 0;
  let parenDepth = 0;
  let bracketDepth = 0;
  let i = 0;

  while (i < body.length) {
    const rawEnd = matchRustRawStringEnd(body, i);
    if (rawEnd !== -1) {
      i = rawEnd;
      continue;
    }
    const ch = body[i];
    if (ch === '"') {
      i = matchRustStringEnd(body, i);
      continue;
    }
    if (ch === "'") {
      const charMatch = RUST_CHAR_LITERAL_RE.exec(body.slice(i));
      if (charMatch !== null) {
        i += charMatch[0].length;
        continue;
      }
    }
    if (ch === "{") {
      braceDepth += 1;
    } else if (ch === "}") {
      braceDepth -= 1;
    } else if (ch === "(") {
      parenDepth += 1;
    } else if (ch === ")") {
      parenDepth -= 1;
    } else if (ch === "[") {
      bracketDepth += 1;
    } else if (ch === "]") {
      bracketDepth -= 1;
    } else if (ch === "," && braceDepth === 0 && parenDepth === 0 && bracketDepth === 0) {
      parts.push(body.slice(start, i));
      start = i + 1;
    }
    i += 1;
  }
  parts.push(body.slice(start));
  return parts;
}

/**
 * Parses `pub enum <enumName>` and `impl <enumName> { pub const fn as_str(self) -> &'static str }`
 * directly from Rust source, asserting strict 1:1 variant-order parity and rejecting wildcards
 * or unexpected match arm syntax.
 */
function extractRustEnumAsStrCodes(source: string, enumName: string): readonly string[] {
  const stripped = stripRustComments(source);
  const masked = maskRustLiteralInteriors(stripped);

  const enumRe = new RegExp(`\\bpub\\s+enum\\s+${enumName}\\s*\\{`, "g");
  const enumMatches = [...masked.matchAll(enumRe)];
  if (enumMatches.length !== 1) {
    throw new Error(
      `expected exactly 1 \`pub enum ${enumName}\` declaration, found ${enumMatches.length}`,
    );
  }
  const enumMatch = enumMatches[0];
  if (enumMatch === undefined || enumMatch.index === undefined) {
    throw new Error(`missing match offset for \`pub enum ${enumName}\``);
  }
  const enumOpenBrace = enumMatch.index + enumMatch[0].length - 1;
  const enumCloseBrace = findMatchingBrace(stripped, enumOpenBrace);
  const enumBody = stripped.slice(enumOpenBrace + 1, enumCloseBrace);

  const enumVariants: string[] = [];
  for (const rawItem of splitTopLevelCommas(enumBody)) {
    const cleaned = rawItem.replace(/#\[[^\]]*\]/g, "").trim();
    if (cleaned.length === 0) {
      continue;
    }
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(cleaned)) {
      throw new Error(`unexpected variant syntax in \`pub enum ${enumName}\`: ${cleaned}`);
    }
    enumVariants.push(cleaned);
  }
  if (enumVariants.length === 0) {
    throw new Error(`\`pub enum ${enumName}\` declares zero variants`);
  }

  const implRe = new RegExp(`\\bimpl\\s+${enumName}\\s*\\{`, "g");
  const asStrRe = /\bpub\s+const\s+fn\s+as_str\s*\(\s*self\s*\)\s*->\s*&\s*'static\s+str\s*\{/g;
  const asStrBodies: string[] = [];

  for (const implMatch of masked.matchAll(implRe)) {
    if (implMatch.index === undefined) {
      continue;
    }
    const implOpenBrace = implMatch.index + implMatch[0].length - 1;
    const implCloseBrace = findMatchingBrace(stripped, implOpenBrace);
    const implBody = stripped.slice(implOpenBrace + 1, implCloseBrace);
    const maskedImplBody = masked.slice(implOpenBrace + 1, implCloseBrace);

    for (const fnMatch of maskedImplBody.matchAll(asStrRe)) {
      if (fnMatch.index === undefined) {
        continue;
      }
      const fnOpenBrace = fnMatch.index + fnMatch[0].length - 1;
      const fnCloseBrace = findMatchingBrace(implBody, fnOpenBrace);
      asStrBodies.push(implBody.slice(fnOpenBrace + 1, fnCloseBrace));
    }
  }

  if (asStrBodies.length !== 1) {
    throw new Error(
      `expected exactly 1 \`${enumName}::as_str\` implementation, found ${asStrBodies.length}`,
    );
  }
  const fnBody = asStrBodies[0]?.trim() ?? "";
  const matchHeader = /^match\s+self\s*\{/.exec(fnBody);
  if (matchHeader === null) {
    throw new Error(`\`${enumName}::as_str\` body must consist strictly of \`match self { ... }\``);
  }
  const matchOpenBrace = matchHeader[0].length - 1;
  const matchCloseBrace = findMatchingBrace(fnBody, matchOpenBrace);
  if (fnBody.slice(matchCloseBrace + 1).trim().length !== 0) {
    throw new Error(`unexpected trailing tokens after \`match self\` in \`${enumName}::as_str\``);
  }
  const matchBody = fnBody.slice(matchOpenBrace + 1, matchCloseBrace);

  const armRe = new RegExp(
    `^(?:Self|${enumName})::([A-Za-z_][A-Za-z0-9_]*)\\s*=>\\s*"([^"\\\\]+)"$`,
  );
  const parsedVariants: string[] = [];
  const parsedCodes: string[] = [];
  const seenVariants = new Set<string>();

  for (const rawArm of splitTopLevelCommas(matchBody)) {
    const arm = rawArm.trim();
    if (arm.length === 0) {
      continue;
    }
    if (/^_\s*=>/.test(arm)) {
      throw new Error(`wildcard match arm is forbidden in \`${enumName}::as_str\`: ${arm}`);
    }
    const armMatch = armRe.exec(arm);
    if (armMatch === null) {
      throw new Error(`unexpected match arm syntax in \`${enumName}::as_str\`: ${arm}`);
    }
    const variant = armMatch[1];
    const wireCode = armMatch[2];
    if (variant === undefined || wireCode === undefined) {
      throw new Error(`failed to parse match arm in \`${enumName}::as_str\`: ${arm}`);
    }
    if (seenVariants.has(variant)) {
      throw new Error(`duplicate variant \`${variant}\` in \`${enumName}::as_str\``);
    }
    seenVariants.add(variant);
    parsedVariants.push(variant);
    parsedCodes.push(wireCode);
  }

  const enumSet = new Set(enumVariants);
  const missing = enumVariants.filter((v) => !seenVariants.has(v));
  const extra = parsedVariants.filter((v) => !enumSet.has(v));
  if (missing.length > 0 || extra.length > 0) {
    throw new Error(
      `\`${enumName}::as_str\` variants do not match \`pub enum ${enumName}\` (missing: [${missing.join(", ")}], extra: [${extra.join(", ")}])`,
    );
  }
  for (let i = 0; i < enumVariants.length; i += 1) {
    if (parsedVariants[i] !== enumVariants[i]) {
      throw new Error(
        `\`${enumName}::as_str\` variant order mismatch at index ${i}: expected \`${enumVariants[i]}\`, got \`${parsedVariants[i]}\``,
      );
    }
  }

  return parsedCodes;
}

function minimalSpec(): DocumentSpec {
  return {
    defaultPageSize: { width: 960, height: 540 },
    themes: {
      light: {
        colors: { ink: "#111827" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
          },
        },
        tableStyles: {},
      },
    },
    defaultTheme: "light",
    pages: [{ type: "page" }],
  };
}

describe("errors contract", () => {
  it("matches every f10-core ErrorCode::as_str variant in exact order plus 4 runtime lifecycle codes", () => {
    const errorRs = readFileSync(resolve(REPO_ROOT, "crates/f10-core/src/error.rs"), "utf8");
    const rustCoreErrorCodes = extractRustEnumAsStrCodes(errorRs, "ErrorCode");

    expect(rustCoreErrorCodes.length).toBeGreaterThan(0);
    expect(new Set(CORE_ERROR_CODES).size).toBe(CORE_ERROR_CODES.length);
    expect(CORE_ERROR_CODES).toEqual(rustCoreErrorCodes);

    expect(RUNTIME_ERROR_CODES).toEqual([
      "NOT_INITIALIZED",
      "INIT_IN_PROGRESS",
      "INIT_FAILED",
      "HANDLE_DISPOSED",
    ]);

    expect(new Set(ERROR_CODES).size).toBe(ERROR_CODES.length);
    expect(ERROR_CODES).toEqual([...rustCoreErrorCodes, ...RUNTIME_ERROR_CODES]);

    for (const code of CORE_ERROR_CODES) {
      expect(isCoreErrorCode(code)).toBe(true);
      expect(isRuntimeErrorCode(code)).toBe(false);
      expect(isErrorCode(code)).toBe(true);
    }
    for (const code of RUNTIME_ERROR_CODES) {
      expect(isCoreErrorCode(code)).toBe(false);
      expect(isRuntimeErrorCode(code)).toBe(true);
      expect(isErrorCode(code)).toBe(true);
    }
    for (const invalid of [
      "INVALID_CAPTION_OPTIONS",
      "UNSUPPORTED_VARIABLE_FONT",
      "UNKNOWN_CUSTOM_CODE",
      "",
      42,
      null,
      undefined,
    ]) {
      expect(isCoreErrorCode(invalid)).toBe(false);
      expect(isRuntimeErrorCode(invalid)).toBe(false);
      expect(isErrorCode(invalid)).toBe(false);
    }

    const rehydrated = rehydrateF10Error({
      name: "F10Error",
      code: "HANDLE_DISPOSED",
      message: "handle disposed across realms",
    });
    expect(rehydrated).toBeInstanceOf(F10Error);
    expect(rehydrated?.code).toBe("HANDLE_DISPOSED");
    expect(rehydrated !== undefined && Object.hasOwn(rehydrated, "astPath")).toBe(false);

    for (const emitCode of [
      "PPTX_EMIT_FAILED",
      "INVALID_PPTX_OPTIONS",
      "RASTER_EMIT_FAILED",
      "INVALID_RASTER_OPTIONS",
      "INVALID_FRAME_STATE",
    ] as const) {
      const rehydratedEmit = rehydrateF10Error({
        name: "F10Error",
        code: emitCode,
        message: `synthetic ${emitCode}`,
      });
      expect(rehydratedEmit).toBeInstanceOf(F10Error);
      expect(rehydratedEmit?.code).toBe(emitCode);
      expect(rehydratedEmit !== undefined && Object.hasOwn(rehydratedEmit, "astPath")).toBe(false);
    }

    const rehydratedDupId = rehydrateF10Error({
      name: "F10Error",
      code: "DUPLICATE_NODE_ID",
      message: 'duplicate node id "hero" on page 1',
      astPath: "pages[0].root.children[1].node.id",
    });
    expect(rehydratedDupId).toBeInstanceOf(F10Error);
    expect(rehydratedDupId?.code).toBe("DUPLICATE_NODE_ID");
    expect(rehydratedDupId?.astPath).toBe("pages[0].root.children[1].node.id");
    expect(rehydratedDupId !== undefined && Object.hasOwn(rehydratedDupId, "astPath")).toBe(true);

    // Type-level check of FrameState / SpotlightSpec / TransitionSpec DTO shapes.
    const sampleSpotlight: SpotlightSpec = {
      cutouts: [
        {
          region: { type: "target", target: { type: "node", id: "hero" } },
          padding: 4,
          radius: 4,
          weight: 1,
        },
      ],
      dimOpacity: 0.25,
      opacity: 1,
    };
    const sampleFrameState: FrameState = {
      overrides: [
        {
          target: { type: "node", id: "hero" },
          opacity: 0.5,
        },
      ],
      spotlight: sampleSpotlight,
    };
    const sampleTransition: TransitionSpec = {
      kind: { type: "slide", direction: "left" },
      progress: 0.5,
      fromState: sampleFrameState,
    };
    expect(sampleSpotlight.cutouts[0]?.weight).toBe(1);
    expect(sampleTransition.progress).toBe(0.5);
  });

  it("sets F10Error astPath as own property iff options.astPath is defined", () => {
    const withoutPath = new F10Error("EMIT_BLOCKED", "blocked");
    expect(withoutPath).toBeInstanceOf(Error);
    expect(withoutPath).toBeInstanceOf(F10Error);
    expect(isF10Error(withoutPath)).toBe(true);
    expect(isF10Error(new Error("plain"))).toBe(false);
    expect(withoutPath.name).toBe("F10Error");
    expect(withoutPath.code).toBe("EMIT_BLOCKED");
    expect(withoutPath.message).toBe("blocked");
    expect(withoutPath.astPath).toBeUndefined();
    expect(Object.hasOwn(withoutPath, "astPath")).toBe(false);
    expect(Object.hasOwn(withoutPath, "cause")).toBe(false);

    const cause = new Error("root cause");
    const withPath = new F10Error("INVALID_VALUE", "bad width", {
      astPath: "pages[0].root.width",
      cause,
    });
    expect(withPath.code).toBe("INVALID_VALUE");
    expect(withPath.astPath).toBe("pages[0].root.width");
    expect(Object.hasOwn(withPath, "astPath")).toBe(true);
    expect(withPath.cause).toBe(cause);
  });

  it("formats unknown values and errors safely without throwing on null-prototype, Symbol, or hostile traps", () => {
    expect(formatUnknownValue("plain")).toBe("plain");
    expect(formatUnknownValue(42)).toBe("42");
    expect(formatUnknownValue(-0)).toBe("0");
    expect(formatUnknownValue(Number.NaN)).toBe("NaN");
    expect(formatUnknownValue(Number.POSITIVE_INFINITY)).toBe("Infinity");
    expect(formatUnknownValue(true)).toBe("true");
    expect(formatUnknownValue(9n)).toBe("9");
    expect(formatUnknownValue(null)).toBe("null");
    expect(formatUnknownValue(undefined)).toBe("undefined");
    expect(formatUnknownValue(Symbol("tok"))).toBe("Symbol(tok)");

    const nullProto: unknown = Object.create(null);
    expect(formatUnknownValue(nullProto)).toBe("[Object: null prototype]");
    expect(describeError(nullProto)).toBe("[Object: null prototype]");

    const nullProtoWithCustomToString: unknown = Object.assign(Object.create(null), {
      toString: () => "null-proto-custom",
    });
    expect(formatUnknownValue(nullProtoWithCustomToString)).toBe("null-proto-custom");

    const nullProtoThrowingToString: unknown = Object.assign(Object.create(null), {
      toString: () => {
        throw new Error("toString boom");
      },
    });
    expect(formatUnknownValue(nullProtoThrowingToString)).toBe("[Object: null prototype]");

    const hostileToString = {
      toString(): string {
        throw new Error("hostile toString");
      },
    };
    expect(formatUnknownValue(hostileToString)).toBe("[object Object]");
    expect(describeError(hostileToString)).toBe("[object Object]");

    const hostileToPrimitive = {
      [Symbol.toPrimitive](): string {
        throw new Error("hostile toPrimitive");
      },
    };
    expect(formatUnknownValue(hostileToPrimitive)).toBe("[object Object]");

    const hostileAllTraps = {
      [Symbol.toPrimitive](): string {
        throw new Error("prim boom");
      },
      toString(): string {
        throw new Error("str boom");
      },
      get [Symbol.toStringTag](): string {
        throw new Error("tag boom");
      },
    };
    expect(formatUnknownValue(hostileAllTraps)).toBe("[unprintable value]");
    expect(describeError(hostileAllTraps)).toBe("[unprintable value]");

    const hostileProxy = new Proxy(
      {},
      {
        get(): never {
          throw new Error("proxy get boom");
        },
        getPrototypeOf(): never {
          throw new Error("proxy proto boom");
        },
      },
    );
    expect(formatUnknownValue(hostileProxy)).toBe("[unprintable value]");
    expect(describeError(hostileProxy)).toBe("[unprintable value]");

    expect(describeError(new Error("explicit message"))).toBe("explicit message");
    expect(describeError(new Error(""))).toBe("Error");
    const throwingMessageErr = new Error("ignored");
    Object.defineProperty(throwingMessageErr, "message", {
      get(): never {
        throw new Error("message getter boom");
      },
    });
    expect(describeError(throwingMessageErr)).toBe("[object Error]");

    const crossRealmErr: unknown = runInNewContext('new Error("cross-realm-boom")');
    expect(describeError(crossRealmErr)).toBe("Error: cross-realm-boom");
  });
});

describe("diagnostics & audit wire contracts", () => {
  it("matches every f10-core DiagnosticCode::as_str variant in exact order", () => {
    const diagnosticRs = readFileSync(
      resolve(REPO_ROOT, "crates/f10-core/src/diagnostic.rs"),
      "utf8",
    );
    const rustDiagnosticCodes = extractRustEnumAsStrCodes(diagnosticRs, "DiagnosticCode");

    expect(rustDiagnosticCodes.length).toBeGreaterThan(0);
    expect(new Set(DIAGNOSTIC_CODES).size).toBe(DIAGNOSTIC_CODES.length);
    expect(DIAGNOSTIC_CODES).toEqual(rustDiagnosticCodes);

    for (const code of DIAGNOSTIC_CODES) {
      expect(isDiagnosticCode(code)).toBe(true);
    }
    expect(isDiagnosticCode("CUSTOM_CHECK")).toBe(false);
    expect(isDiagnosticCode(42)).toBe(false);

    const coreDiag: Diagnostic = {
      code: "OVERFLOW",
      severity: "error",
      page: 1,
      pageId: "cover",
      nodeId: 3,
      astPath: "pages[0].root",
      label: "body",
      message: "overflow by 12pt",
    };

    expect(coreDiag.code).toBe("OVERFLOW");
  });

  it("self-tests Rust enum/as_str extractor against rustfmt wraps, string/comment edge cases, and malformed inputs", () => {
    const complexValidSource = `
      // Comment containing { braces } and "quotes" and /* nested
      pub enum OtherCode {
        First,
      }
      impl OtherCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::First => "FIRST",
          }
        }
      }

      pub enum SampleCode {
        Alpha,
        VeryLongBetaVariant,
      }

      impl SampleCode {
        pub const fn helper(&self) -> &'static str {
          // URL inside string literal with braces and // comment markers must not break brace matching
          let _url = "https://example.com/{not-a-brace}//keep/*keep*/";
          let _ch = '}';
          let _raw = r#"{"a": 1} // raw"#;
          "ok"
        }
      }

      impl SampleCode {
        /* outer /* nested { block } comment */ still comment */
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => "ALPHA",
            Self::VeryLongBetaVariant =>
              "VERY_LONG_BETA_VARIANT",
          }
        }
      }
    `;
    expect(extractRustEnumAsStrCodes(complexValidSource, "SampleCode")).toEqual([
      "ALPHA",
      "VERY_LONG_BETA_VARIANT",
    ]);

    // String, raw-string, and char literals containing dummy `pub enum` / `impl` / `as_str` headers
    // must be ignored when scanning headers while keeping real `as_str` match body strings intact.
    const sourceWithDummyHeadersInLiterals = `
      const DUMMY_IMPL: &str = "impl ErrorCode { pub fn as_str() {} }";
      const DUMMY_ENUM: &str = "pub enum ErrorCode { Fake }";
      const DUMMY_RAW: &str = r#"
        pub enum ErrorCode { FakeRaw }
        impl ErrorCode {
          pub const fn as_str(self) -> &'static str {
            match self {
              Self::FakeRaw => "FAKE_RAW",
            }
          }
        }
      "#;
      const DUMMY_CHAR: char = '{';

      pub enum ErrorCode {
        Alpha,
        Beta,
      }

      impl ErrorCode {
        pub const fn helper(&self) -> &'static str {
          let _fake = "pub const fn as_str(self) -> &'static str { match self {} }";
          "ok"
        }
      }

      impl ErrorCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => "ALPHA",
            Self::Beta => "BETA",
          }
        }
      }
    `;
    expect(extractRustEnumAsStrCodes(sourceWithDummyHeadersInLiterals, "ErrorCode")).toEqual([
      "ALPHA",
      "BETA",
    ]);

    // Missing variant in match.
    const missingVariant = `
      pub enum SampleCode { Alpha, Beta }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => "ALPHA",
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(missingVariant, "SampleCode")).toThrow(
      /missing: \[Beta\]/,
    );

    // Reordered variants between pub enum and as_str match.
    const reorderedVariants = `
      pub enum SampleCode { Alpha, Beta }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Beta => "BETA",
            Self::Alpha => "ALPHA",
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(reorderedVariants, "SampleCode")).toThrow(
      /variant order mismatch/,
    );

    // Wildcard `_ =>` arm rejected.
    const wildcardArm = `
      pub enum SampleCode { Alpha, Beta }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => "ALPHA",
            _ => "BETA",
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(wildcardArm, "SampleCode")).toThrow(
      /wildcard match arm is forbidden/,
    );

    // Unexpected arm syntax (or-pattern, non-literal RHS, extra variant).
    const orPatternArm = `
      pub enum SampleCode { Alpha, Beta }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha | Self::Beta => "ALPHA",
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(orPatternArm, "SampleCode")).toThrow(
      /unexpected match arm syntax/,
    );

    const nonLiteralRhs = `
      pub enum SampleCode { Alpha }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => ALPHA_CONST,
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(nonLiteralRhs, "SampleCode")).toThrow(
      /unexpected match arm syntax/,
    );

    const extraVariant = `
      pub enum SampleCode { Alpha }
      impl SampleCode {
        pub const fn as_str(self) -> &'static str {
          match self {
            Self::Alpha => "ALPHA",
            Self::Ghost => "GHOST",
          }
        }
      }
    `;
    expect(() => extractRustEnumAsStrCodes(extraVariant, "SampleCode")).toThrow(/extra: \[Ghost\]/);
  });

  it("models audit wire types 1:1 with f10-core and f10-wasm", () => {
    const face: FontFaceInfo = {
      id: 0,
      blobId: 0,
      faceIndex: 0,
      family: "Instrument Sans",
      weight: 400,
      slant: "normal",
    };
    const wghtAxis: FontAxisInfo = { tag: "wght", min: 100, default: 400, max: 900 };
    const variableFace: FontFaceInfo = {
      id: 1,
      blobId: 1,
      faceIndex: 0,
      family: "Variable Sans",
      weight: 400,
      slant: "normal",
      axes: [wghtAxis],
    };
    const mdOpts: MarkdownOptions = { pages: [1, "summary"], wrappers: "collapsed" };
    const debugOpts: DebugPdfOptions = { pages: [1], wrappers: "expanded" };
    const pptxOpts: PptxOptions = { fontMap: { "Instrument Sans": "Arial" } };
    const rasterScaleSize: RasterSize = { type: "scale", scale: 2 };
    const rasterCanvasSize: RasterSize = { type: "canvas", width: 1920, height: 1080 };
    const rasterOpts: RasterOptions = { size: rasterScaleSize };
    const pixelSize: PixelSize = { width: 1920, height: 1080 };
    const rasterFrame: RasterFrame = {
      width: 1,
      height: 1,
      data: new Uint8Array([255, 255, 255, 255]),
    };
    const pageSummary: PageSummary = {
      page: 1,
      pageId: "p1",
      pageNumber: "1",
      bookmark: "Cover",
      theme: "light",
      size: { width: 960, height: 540 },
      nodeCount: 4,
      errorCount: 0,
      warningCount: 0,
    };
    const docSummary: DocumentSummary = {
      title: "Deck",
      pageCount: 1,
      nodeCount: 4,
      errorCount: 0,
      warningCount: 0,
      canEmitPdf: true,
      diagnosticsByCode: {},
      pages: [pageSummary],
    };
    const chartTarget: ChartTarget = { kind: "bar", categoryIndex: 0 };
    const chartTargetEntry: ChartTargetEntry = {
      target: chartTarget,
      label: "Q1",
      hasShape: true,
      hasLabel: true,
      rect: { x: 24, y: 18, width: 60, height: 140 },
    };
    const docTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "rev",
              kind: "chart",
              astPath: "pages[0].root",
              rect: { x: 0, y: 0, width: 400, height: 200 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1"],
                series: [],
                marks: [],
                targets: [chartTargetEntry],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    expect(docTargets.pages[0]?.nodes[0]?.id).toBe("rev");

    expect(face.family).toBe("Instrument Sans");
    expect(face.axes).toBeUndefined();
    expect(variableFace.axes).toEqual([{ tag: "wght", min: 100, default: 400, max: 900 }]);
    expect(mdOpts.wrappers).toBe("collapsed");
    expect(debugOpts.wrappers).toBe("expanded");
    expect(pptxOpts.fontMap).toEqual({ "Instrument Sans": "Arial" });
    expect(rasterOpts.size).toEqual(rasterScaleSize);
    expect(rasterCanvasSize.type).toBe("canvas");
    expect(pixelSize).toEqual({ width: 1920, height: 1080 });
    expect(rasterFrame.data.byteLength).toBe(4);
    expect(docSummary.canEmitPdf).toBe(true);
  });

  it("decodes optional ChartTargetEntry.rect with -0.0 normalization and rejects malformed rect payloads (Scenario 3)", () => {
    const validRaw = `{"pages":[{"page":1,"pageId":"p1","size":{"width":960,"height":540},"nodes":[{"id":"rev","kind":"chart","astPath":"pages[0].root","rect":{"x":0,"y":0,"width":400,"height":200},"detail":{"type":"chart","preset":"timelineBars","categories":["Q1","Q2"],"series":[],"marks":[],"targets":[{"target":{"kind":"bar","categoryIndex":0},"label":"Q1","hasShape":true,"hasLabel":true,"rect":{"x":-0.0,"y":-0.0,"width":48.5,"height":120.25}},{"target":{"kind":"bar","categoryIndex":1},"label":"Q2","hasShape":false,"hasLabel":false}]}}],"spans":[]}]}`;
    const decoded = decodeDocumentTargets(validRaw);
    const chartDetail = decoded.pages[0]?.nodes[0]?.detail;
    expect(chartDetail?.type).toBe("chart");
    if (chartDetail?.type === "chart") {
      const e0 = chartDetail.targets[0];
      const e1 = chartDetail.targets[1];
      expect(e0?.rect).toEqual({ x: 0, y: 0, width: 48.5, height: 120.25 });
      expect(Object.isFrozen(e0?.rect)).toBe(true);
      expect(Object.is(e0?.rect?.x, 0)).toBe(true);
      expect(Object.is(e0?.rect?.y, 0)).toBe(true);
      expect(e1).toBeDefined();
      expect(Object.hasOwn(e1 ?? {}, "rect")).toBe(false);
    }

    const malformedRectLiterals: readonly string[] = [
      "null",
      "[]",
      '"bad"',
      "42",
      "true",
      '{"x":0,"y":0,"width":-1,"height":10}',
      '{"x":0,"y":0,"width":10,"height":-0.25}',
      '{"x":1e309,"y":0,"width":10,"height":10}',
      '{"x":0,"y":-1e309,"width":10,"height":10}',
      '{"x":0,"y":0,"width":1e309,"height":10}',
      '{"x":0,"y":0,"width":10,"height":1e309}',
      '{"x":"NaN","y":0,"width":10,"height":10}',
      '{"x":0,"y":0,"width":10}',
    ];
    for (const rectLiteral of malformedRectLiterals) {
      const payload = `{"pages":[{"page":1,"size":{"width":960,"height":540},"nodes":[{"id":"rev","kind":"chart","astPath":"pages[0].root","rect":{"x":0,"y":0,"width":400,"height":200},"detail":{"type":"chart","preset":"timelineBars","categories":["Q1"],"series":[],"marks":[],"targets":[{"target":{"kind":"bar","categoryIndex":0},"label":"Q1","hasShape":true,"hasLabel":true,"rect":${rectLiteral}}]}}],"spans":[]}]}`;
      let caught: unknown;
      try {
        decodeDocumentTargets(payload);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught, rectLiteral).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code, rectLiteral).toBe("INVALID_JSON");
      }
    }
  });
});

describe("BuiltDocument & AssetSource contract", () => {
  it("constructs BuiltDocument, validates AssetSource, and distinguishes DocumentInput", () => {
    const spec = minimalSpec();
    const rawBytes = new Uint8Array([1, 2]);
    const built = builtDocument({
      spec,
      assets: {
        hero: assetBytes(rawBytes),
        logo: assetFile("./logo.svg"),
      },
    });

    const specInput: DocumentInput = spec;
    const builtInput: DocumentInput = built;
    expect(isBuiltDocument(builtInput)).toBe(true);
    expect(isBuiltDocument(specInput)).toBe(false);
    expect(Reflect.apply(isBuiltDocument, undefined, [[]])).toBe(false);
    expect(Reflect.apply(isBuiltDocument, undefined, [{ spec: [] }])).toBe(false);

    expect(built.spec).toBe(spec);
    expect(built.assets?.hero).toEqual({ type: "bytes", bytes: rawBytes });
    expect(built.assets?.logo).toEqual({ type: "file", path: "./logo.svg" });

    const minimalBuilt = builtDocument({ spec });
    expect(Object.hasOwn(minimalBuilt, "assets")).toBe(false);

    // Preserve own __proto__ asset key without mutating assets prototype.
    const protoAssets: Record<string, ReturnType<typeof assetFile>> = {};
    Object.defineProperty(protoAssets, "__proto__", {
      value: assetFile("./proto.svg"),
      enumerable: true,
      writable: true,
      configurable: true,
    });
    const builtWithProtoAsset = builtDocument({ spec, assets: protoAssets });
    expect(builtWithProtoAsset.assets).toBeDefined();
    if (builtWithProtoAsset.assets !== undefined) {
      expect(Object.getPrototypeOf(builtWithProtoAsset.assets)).toBe(Object.prototype);
      expect(Object.hasOwn(builtWithProtoAsset.assets, "__proto__")).toBe(true);
      expect(JSON.stringify(builtWithProtoAsset.assets)).toBe(
        '{"__proto__":{"type":"file","path":"./proto.svg"}}',
      );
    }
  });

  it("accepts valid Uint8Array views (empty, Buffer, subarray, in-bounds RAB) and rejects non-Uint8Array, detached, and OOB RAB views", () => {
    const buf = Buffer.from([10, 20]);
    expect(assetBytes(buf)).toEqual({ type: "bytes", bytes: buf });

    const empty = new Uint8Array(0);
    expect(assetBytes(empty)).toEqual({ type: "bytes", bytes: empty });

    const sub = new Uint8Array([1, 2, 3, 4]).subarray(1, 3);
    expect(assetBytes(sub)).toEqual({ type: "bytes", bytes: sub });

    const rabInBounds = new ArrayBuffer(16, { maxByteLength: 32 });
    const inBoundsView = new Uint8Array(rabInBounds, 4, 4);
    rabInBounds.resize(12);
    expect(assetBytes(inBoundsView)).toEqual({ type: "bytes", bytes: inBoundsView });

    const detachedBuf = new ArrayBuffer(8);
    const detachedView = new Uint8Array(detachedBuf);
    detachedBuf.transfer();

    const detachedZeroBuf = new ArrayBuffer(8);
    const detachedZeroView = new Uint8Array(detachedZeroBuf, 0, 0);
    detachedZeroBuf.transfer();

    const rabFixedOob = new ArrayBuffer(16, { maxByteLength: 32 });
    const rabFixedView = new Uint8Array(rabFixedOob, 8, 4);
    rabFixedOob.resize(10);

    const rabTrackingOob = new ArrayBuffer(16, { maxByteLength: 32 });
    const rabTrackingView = new Uint8Array(rabTrackingOob, 8);
    rabTrackingOob.resize(4);

    const invalidInputs: readonly unknown[] = [
      null,
      undefined,
      [1, 2, 3],
      "bytes",
      new Int8Array([1, 2]),
      new ArrayBuffer(4),
      { [Symbol.toStringTag]: "Uint8Array", length: 2 },
      detachedView,
      detachedZeroView,
      rabFixedView,
      rabTrackingView,
    ];
    for (const invalid of invalidInputs) {
      let caught: unknown;
      try {
        Reflect.apply(assetBytes, undefined, [invalid]);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
  });

  it("rejects empty or whitespace-only paths in assetFile", () => {
    for (const badPath of ["", "   ", "\t\n"]) {
      let caught: unknown;
      try {
        assetFile(badPath);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }
  });

  it("rejects non-object inputs, missing/non-object spec (e.g. positional args), and non-object assets in builtDocument", () => {
    const spec = minimalSpec();
    const invalidInputs: readonly unknown[] = [
      null,
      undefined,
      "spec",
      42,
      [],
      // Common mistake in plain JS or type-stripped TS: passing `spec` directly instead of `{ spec, assets }`
      spec,
      {},
      { spec: undefined },
      { spec: null },
      { spec: [] },
      { spec: "raw" },
      { spec, assets: null },
      { spec, assets: [] },
      { spec, assets: "assets" },
    ];

    for (const invalid of invalidInputs) {
      let caught: unknown;
      try {
        Reflect.apply(builtDocument, undefined, [invalid]);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
  });

  it("enforces strict BuiltDocument own keys, rejects unknown own keys (even undefined) and non-plain instances, and ignores prototype-chain keys", () => {
    const spec = minimalSpec();

    // Null-prototype BuiltDocument with own spec is accepted by both isBuiltDocument and builtDocument.
    const nullProtoBuilt: unknown = Object.create(null);
    if (typeof nullProtoBuilt === "object" && nullProtoBuilt !== null) {
      Reflect.set(nullProtoBuilt, "spec", spec);
    }
    expect(isBuiltDocument(nullProtoBuilt)).toBe(true);
    expect(Reflect.apply(builtDocument, undefined, [nullProtoBuilt])).toEqual({ spec });

    // Non-plain instances are rejected by isBuiltDocument and builtDocument.
    const nonPlainValues: readonly unknown[] = [
      new Date(),
      new Map(),
      new Set(),
      /re/,
      new Uint8Array([1, 2]),
      Object.create({ spec }),
    ];
    for (const bad of nonPlainValues) {
      expect(isBuiltDocument(bad)).toBe(false);
      expect(isBuiltDocument({ spec: bad })).toBe(false);
    }

    const strictInvalidEnvelopes: readonly unknown[] = [
      ...nonPlainValues,
      ...nonPlainValues.map((bad) => ({ spec: bad })),
      ...nonPlainValues.map((bad) => ({ spec, assets: bad })),
      { spec, asset: { hero: assetFile("./hero.png") } },
      { spec, extra: undefined },
      { spec, assets: {}, unknownKey: true },
    ];
    for (const invalid of strictInvalidEnvelopes) {
      let caught: unknown;
      try {
        Reflect.apply(builtDocument, undefined, [invalid]);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }

    // Prototype-chain `spec` and `assets` are never read via Object.prototype lookup.
    const objProto: unknown = Object.getPrototypeOf({});
    if (typeof objProto === "object" && objProto !== null) {
      Reflect.defineProperty(objProto, "spec", {
        value: spec,
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "assets", {
        value: { polluted: assetFile("./polluted.png") },
        configurable: true,
        writable: true,
      });
      try {
        expect(isBuiltDocument({})).toBe(false);
        let missingSpecErr: unknown;
        try {
          Reflect.apply(builtDocument, undefined, [{}]);
        } catch (err: unknown) {
          missingSpecErr = err;
        }
        expect(missingSpecErr).toBeInstanceOf(F10Error);
        if (isF10Error(missingSpecErr)) {
          expect(missingSpecErr.code).toBe("INVALID_VALUE");
        }

        const builtOnlySpec = builtDocument({ spec });
        expect(Object.hasOwn(builtOnlySpec, "assets")).toBe(false);
        expect(Object.hasOwn(builtOnlySpec, "fonts")).toBe(false);
        expect(Object.hasOwn(builtOnlySpec, "bundledLatin")).toBe(false);
      } finally {
        Reflect.deleteProperty(objProto, "spec");
        Reflect.deleteProperty(objProto, "assets");
      }
    }
  });

  it("validates fontDir(), BuiltDocument.fonts shallow copy/dense-array rules, and bundledLatin boolean", () => {
    const spec = minimalSpec();
    const rawBytes = new Uint8Array([1, 2, 3, 4]);
    const dirSource = fontDir("fonts");
    expect(dirSource).toEqual({ type: "dir", path: "fonts" });

    // Reject empty / whitespace-only / non-string fontDir paths
    for (const badPath of ["", "   ", "\t\n", 123, null, undefined]) {
      let caught: unknown;
      try {
        Reflect.apply(fontDir, undefined, [badPath]);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }

    // Shallow-copies dense fonts array and preserves explicit bundledLatin boolean
    const callerFonts: FontSource[] = [assetBytes(rawBytes), assetFile("a.ttf"), dirSource];
    const built = builtDocument({ spec, fonts: callerFonts, bundledLatin: false });
    expect(built.fonts).toEqual([assetBytes(rawBytes), assetFile("a.ttf"), dirSource]);
    expect(built.fonts).not.toBe(callerFonts);
    callerFonts.push(assetFile("mutated.ttf"));
    expect(built.fonts).toHaveLength(3);
    expect(built.bundledLatin).toBe(false);

    // Omits own properties when fonts / bundledLatin / assets are explicitly undefined
    const omitted = builtDocument({
      spec,
      assets: undefined,
      fonts: undefined,
      bundledLatin: undefined,
    });
    expect(Object.hasOwn(omitted, "assets")).toBe(false);
    expect(Object.hasOwn(omitted, "fonts")).toBe(false);
    expect(Object.hasOwn(omitted, "bundledLatin")).toBe(false);

    // Accepts empty dense fonts array
    const emptyFonts = builtDocument({ spec, fonts: [] });
    expect(emptyFonts.fonts).toEqual([]);

    // Rejects non-array fonts, sparse holes, undefined elements, and non-boolean bundledLatin
    const sparseFonts: FontSource[] = [];
    sparseFonts[1] = assetFile("b.ttf");
    const invalidFontDocs: readonly unknown[] = [
      { spec, fonts: null },
      { spec, fonts: "fonts" },
      { spec, fonts: {} },
      { spec, fonts: sparseFonts },
      { spec, fonts: [undefined] },
      { spec, fonts: [assetFile("a.ttf"), undefined] },
      { spec, bundledLatin: "false" },
      { spec, bundledLatin: 0 },
      { spec, bundledLatin: null },
    ];
    for (const invalid of invalidFontDocs) {
      let caught: unknown;
      try {
        Reflect.apply(builtDocument, undefined, [invalid]);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
  });
});
