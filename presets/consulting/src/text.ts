import {
  F10Error,
  emph,
  link,
  normalizeFiniteNumber,
  pageNumber,
  pageRef,
  span,
  strong,
  sup,
  textRun,
  totalPages,
} from "f10-engine";
import type {
  InlineSpec,
  InlinesInput,
  Maybe,
  NodeSpec,
  SpanStyleSpec,
  TextAlign,
} from "f10-engine";

import type { TitleBandMode } from "./tokens.js";
import { formatUnknown } from "./tokens.js";

const PER_SHARE_RE = /(\(\$|\$|\d|^)\u2060?\/\u2060?(sh|SH)\b/g;
const SIGNED_CURRENCY_RE = /([+-])\u2060?\$(?=\d)/g;
const FISCAL_PERIOD_RE = /\b(FY|CY|Q[1-4]) ((?:19|20)\d{2}[A-Za-z]?)\b/g;
const WHITESPACE_RE = /\s/u;

const INLINE_TYPE_MAP: Readonly<Record<InlineSpec["type"], true>> = {
  text: true,
  strong: true,
  emph: true,
  sup: true,
  link: true,
  span: true,
  pageNumber: true,
  totalPages: true,
  pageRef: true,
};
const INLINE_TYPE_TAGS: ReadonlySet<string> = new Set(Object.keys(INLINE_TYPE_MAP));

const NODE_TYPE_MAP: Readonly<Record<NodeSpec["type"], true>> = {
  box: true,
  stack: true,
  row: true,
  grid: true,
  layer: true,
  text: true,
  list: true,
  table: true,
  image: true,
  chart: true,
  rule: true,
};
const NODE_TYPE_TAGS: ReadonlySet<string> = new Set(Object.keys(NODE_TYPE_MAP));

const SPAN_STYLE_KEY_MAP: Readonly<Record<keyof SpanStyleSpec, true>> = {
  textStyle: true,
  fontRole: true,
  size: true,
  weight: true,
  italic: true,
  letterSpacing: true,
  color: true,
  tnum: true,
};
const SPAN_STYLE_KEYS: ReadonlySet<string> = new Set(Object.keys(SPAN_STYLE_KEY_MAP));

function isControlCodePoint(cp: number): boolean {
  return cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f);
}

function hasControlChar(value: string): boolean {
  for (const ch of value) {
    const cp = ch.codePointAt(0);
    if (cp !== undefined && isControlCodePoint(cp)) {
      return true;
    }
  }
  return false;
}

export function isReadonlyArray(value: unknown): value is readonly unknown[] {
  return Array.isArray(value);
}

export { formatUnknown } from "./tokens.js";

export function isPlainRecord(value: unknown): value is object {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function assertPlainRecord(value: unknown, astPath: string): object {
  if (!isPlainRecord(value)) {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${astPath}\`: expected plain object`, {
      astPath,
    });
  }
  return value;
}

export function getOwnProp(obj: object, key: string): unknown {
  return Object.hasOwn(obj, key) ? Reflect.get(obj, key) : undefined;
}

export function getOwnOption<T extends object, K extends keyof T>(
  obj: T | undefined,
  key: K,
): T[K] | undefined {
  return obj !== undefined && Object.hasOwn(obj, key) ? obj[key] : undefined;
}

export function defineDataProperty(target: object, key: string, value: unknown): void {
  Object.defineProperty(target, key, {
    value,
    enumerable: true,
    writable: true,
    configurable: true,
  });
}

export function compactMaybe<T>(items: readonly Maybe<T>[]): T[] {
  const out: T[] = [];
  for (const item of items) {
    if (item !== null && item !== undefined && item !== false) {
      out.push(item);
    }
  }
  return out;
}

export function normalizeMaybe<T>(value: Maybe<T>): T | undefined {
  return value === null || value === undefined || value === false ? undefined : value;
}

export function assertNever(value: never, context: string, astPath?: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    `unexpected ${context} variant: ${formatUnknown(value)}`,
    astPath !== undefined ? { astPath } : undefined,
  );
}

export function parsePositiveInt(value: unknown, astPath: string, label: string): number {
  if (typeof value !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} at \`${astPath}\`: expected positive integer`,
      { astPath },
    );
  }
  const finite = normalizeFiniteNumber(value, astPath);
  if (!Number.isSafeInteger(finite) || finite < 1) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} (${String(finite)}) at \`${astPath}\`: expected safe integer >= 1`,
      { astPath },
    );
  }
  return finite;
}

export function parseNonNegativeNumber(raw: unknown, astPath: string, label: string): number {
  if (typeof raw !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} at \`${astPath}\`: expected number >= 0`,
      { astPath },
    );
  }
  const value = normalizeFiniteNumber(raw, astPath);
  if (value < 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} (${String(value)}) at \`${astPath}\`: must be >= 0`,
      { astPath },
    );
  }
  return value;
}

export function assertNonEmptyString(value: unknown, astPath: string): string {
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: expected non-empty, non-blank string`,
      { astPath },
    );
  }
  return value;
}

export function assertTextAlign(value: unknown, astPath: string): TextAlign {
  if (value === "start" || value === "center" || value === "end") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid align at \`${astPath}\`: expected "start" | "center" | "end"`,
    { astPath },
  );
}

export function assertTitleBand(value: unknown, astPath: string): TitleBandMode {
  if (value === "fixed" || value === "auto") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid titleBand at \`${astPath}\`: expected "fixed" | "auto"`,
    { astPath },
  );
}

export function isInlineSpecCandidate(value: object): boolean {
  const tag = getOwnProp(value, "type");
  if (typeof tag !== "string" || !INLINE_TYPE_TAGS.has(tag)) {
    return false;
  }
  if (tag === "text") {
    return (
      Object.hasOwn(value, "text") &&
      !Object.hasOwn(value, "textStyle") &&
      !Object.hasOwn(value, "runs")
    );
  }
  return true;
}

export function isNodeSpecCandidate(value: object): value is NodeSpec {
  const tag = getOwnProp(value, "type");
  if (typeof tag !== "string" || !NODE_TYPE_TAGS.has(tag)) {
    return false;
  }
  if (tag === "text") {
    return (
      (Object.hasOwn(value, "textStyle") || Object.hasOwn(value, "runs")) &&
      !Object.hasOwn(value, "text")
    );
  }
  return true;
}

/**
 * Deterministic locale-independent uppercasing (`String.prototype.toUpperCase`).
 */
export function upper(value: string): string {
  if (typeof value !== "string") {
    throw new F10Error("INVALID_VALUE", "invalid value for `upper`: expected string", {
      astPath: "value",
    });
  }
  return value.toUpperCase();
}

/**
 * Inserts non-breaking word joiners (`\u2060`) and spaces (`\u00A0`) to prevent awkward line breaks
 * inside per-share units (`$42/sh`), signed currency (`+$12M`), and fiscal/calendar periods (`FY 2026E`).
 * Strictly idempotent.
 */
export function applyFinancialTextRules(value: string): string {
  if (typeof value !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      "invalid value for `applyFinancialTextRules`: expected string",
      { astPath: "value" },
    );
  }
  return value
    .replace(PER_SHARE_RE, "$1\u2060/\u2060$2")
    .replace(SIGNED_CURRENCY_RE, "$1\u2060$")
    .replace(FISCAL_PERIOD_RE, "$1\u00A0$2");
}

function parseSpanStyle(raw: unknown, astPath: string): SpanStyleSpec {
  const obj = assertPlainRecord(raw, astPath);
  for (const key of Object.keys(obj)) {
    if (!SPAN_STYLE_KEYS.has(key)) {
      const keyPath = `${astPath}.${key}`;
      throw new F10Error("INVALID_VALUE", `unknown span style key \`${key}\` at \`${keyPath}\``, {
        astPath: keyPath,
      });
    }
  }
  const out: {
    textStyle?: string;
    fontRole?: string;
    size?: number;
    weight?: number;
    italic?: boolean;
    letterSpacing?: number;
    color?: string;
    tnum?: boolean;
  } = {};

  const textStyle = getOwnProp(obj, "textStyle");
  if (textStyle !== undefined) {
    if (typeof textStyle !== "string") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.textStyle\`: expected string`,
        { astPath: `${astPath}.textStyle` },
      );
    }
    out.textStyle = textStyle;
  }

  const fontRole = getOwnProp(obj, "fontRole");
  if (fontRole !== undefined) {
    if (typeof fontRole !== "string") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.fontRole\`: expected string`,
        { astPath: `${astPath}.fontRole` },
      );
    }
    out.fontRole = fontRole;
  }

  const size = getOwnProp(obj, "size");
  if (size !== undefined) {
    if (typeof size !== "number") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.size\`: expected finite number`,
        { astPath: `${astPath}.size` },
      );
    }
    out.size = normalizeFiniteNumber(size, `${astPath}.size`);
  }

  const weight = getOwnProp(obj, "weight");
  if (weight !== undefined) {
    if (typeof weight !== "number") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.weight\`: expected finite number`,
        { astPath: `${astPath}.weight` },
      );
    }
    out.weight = normalizeFiniteNumber(weight, `${astPath}.weight`);
  }

  const italic = getOwnProp(obj, "italic");
  if (italic !== undefined) {
    if (typeof italic !== "boolean") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.italic\`: expected boolean`,
        { astPath: `${astPath}.italic` },
      );
    }
    out.italic = italic;
  }

  const letterSpacing = getOwnProp(obj, "letterSpacing");
  if (letterSpacing !== undefined) {
    if (typeof letterSpacing !== "number") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.letterSpacing\`: expected finite number`,
        { astPath: `${astPath}.letterSpacing` },
      );
    }
    out.letterSpacing = normalizeFiniteNumber(letterSpacing, `${astPath}.letterSpacing`);
  }

  const color = getOwnProp(obj, "color");
  if (color !== undefined) {
    if (typeof color !== "string") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.color\`: expected string`,
        { astPath: `${astPath}.color` },
      );
    }
    out.color = color;
  }

  const tnum = getOwnProp(obj, "tnum");
  if (tnum !== undefined) {
    if (typeof tnum !== "boolean") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid span style at \`${astPath}.tnum\`: expected boolean`,
        { astPath: `${astPath}.tnum` },
      );
    }
    out.tnum = tnum;
  }

  return out;
}

export function withCycleGuard<T>(
  obj: object,
  astPath: string,
  seen: Set<object>,
  fn: () => T,
  label = "inline",
): T {
  if (seen.has(obj)) {
    throw new F10Error("INVALID_VALUE", `cyclic ${label} reference at \`${astPath}\``, {
      astPath,
    });
  }
  seen.add(obj);
  try {
    return fn();
  } finally {
    seen.delete(obj);
  }
}

function transformInlineArray(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): readonly InlineSpec[] {
  if (!Array.isArray(raw)) {
    throw new F10Error("INVALID_VALUE", `invalid inline runs at \`${astPath}\`: expected array`, {
      astPath,
    });
  }
  return withCycleGuard(raw, astPath, seen, () => {
    const out: InlineSpec[] = [];
    for (let idx = 0; idx < raw.length; idx += 1) {
      const entry: unknown = raw[idx];
      if (entry === null || entry === undefined || entry === false) {
        continue;
      }
      out.push(transformInline(entry, `${astPath}[${String(out.length)}]`, seen));
    }
    return out;
  });
}

function transformInline(raw: unknown, astPath: string, seen: Set<object>): InlineSpec {
  if (typeof raw === "string") {
    return textRun(applyFinancialTextRules(raw));
  }
  if (!isPlainRecord(raw) || !Object.hasOwn(raw, "type")) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid inline run at \`${astPath}\`: expected string or InlineSpec object`,
      { astPath },
    );
  }
  return withCycleGuard(raw, astPath, seen, () => {
    const tag = getOwnProp(raw, "type");
    switch (tag) {
      case "text": {
        if (Object.hasOwn(raw, "textStyle") || Object.hasOwn(raw, "runs")) {
          const detail = Object.hasOwn(raw, "text")
            ? "cannot combine inline `text` with node `textStyle`/`runs`"
            : "expected inline text run, got node property `textStyle`/`runs`";
          throw new F10Error("INVALID_VALUE", `invalid text inline at \`${astPath}\`: ${detail}`, {
            astPath,
          });
        }
        const content = getOwnProp(raw, "text");
        if (typeof content !== "string") {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid text inline at \`${astPath}.text\`: expected string`,
            { astPath: `${astPath}.text` },
          );
        }
        return textRun(applyFinancialTextRules(content));
      }
      case "strong":
        return strong(transformInlineArray(getOwnProp(raw, "runs"), `${astPath}.runs`, seen));
      case "emph":
        return emph(transformInlineArray(getOwnProp(raw, "runs"), `${astPath}.runs`, seen));
      case "sup":
        return sup(transformInlineArray(getOwnProp(raw, "runs"), `${astPath}.runs`, seen));
      case "link": {
        const href = getOwnProp(raw, "href");
        if (typeof href !== "string") {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid link inline at \`${astPath}.href\`: expected string`,
            { astPath: `${astPath}.href` },
          );
        }
        return link(href, transformInlineArray(getOwnProp(raw, "runs"), `${astPath}.runs`, seen));
      }
      case "span":
        return span(
          parseSpanStyle(getOwnProp(raw, "style"), `${astPath}.style`),
          transformInlineArray(getOwnProp(raw, "runs"), `${astPath}.runs`, seen),
        );
      case "pageNumber":
        return pageNumber();
      case "totalPages":
        return totalPages();
      case "pageRef": {
        const targetId = getOwnProp(raw, "targetId");
        if (typeof targetId !== "string") {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid pageRef inline at \`${astPath}.targetId\`: expected string`,
            { astPath: `${astPath}.targetId` },
          );
        }
        return pageRef(targetId);
      }
      default:
        throw new F10Error(
          "INVALID_VALUE",
          `unexpected inline variant at \`${astPath}.type\`: ${formatUnknown(tag)}`,
          { astPath: `${astPath}.type` },
        );
    }
  });
}

export function normalizeFinancialInlines(input: unknown, astPath: string): readonly InlineSpec[] {
  if (typeof input === "string") {
    return [textRun(applyFinancialTextRules(input))];
  }
  const seen = new Set<object>();
  if (Array.isArray(input)) {
    return transformInlineArray(input, astPath, seen);
  }
  return [transformInline(input, `${astPath}[0]`, seen)];
}

/**
 * Normalizes `InlinesInput` and applies `applyFinancialTextRules` strictly to text content runs
 * without modifying `link.href`, `pageNumber`, `totalPages`, or `pageRef.targetId`.
 */
export function applyFinancialInlines(input: InlinesInput): readonly InlineSpec[] {
  return normalizeFinancialInlines(input, "runs");
}

function mapInlineRunText(run: InlineSpec, fn: (value: string) => string): InlineSpec {
  switch (run.type) {
    case "text":
      return textRun(fn(run.text));
    case "strong":
      return strong(mapInlineText(run.runs, fn));
    case "emph":
      return emph(mapInlineText(run.runs, fn));
    case "sup":
      return sup(mapInlineText(run.runs, fn));
    case "link":
      return link(run.href, mapInlineText(run.runs, fn));
    case "span":
      return span(run.style, mapInlineText(run.runs, fn));
    case "pageNumber":
    case "totalPages":
    case "pageRef":
      return run;
    default:
      return assertNever(run, "inline");
  }
}

function mapInlineText(
  runs: readonly InlineSpec[],
  fn: (value: string) => string,
): readonly InlineSpec[] {
  return runs.map((run) => mapInlineRunText(run, fn));
}

export function replaceInlineSpacesWithNbsp(runs: readonly InlineSpec[]): readonly InlineSpec[] {
  return mapInlineText(runs, (value) => value.replaceAll(" ", "\u00A0"));
}

export function uppercaseFinancialInlines(runs: readonly InlineSpec[]): readonly InlineSpec[] {
  return mapInlineText(runs, (value) => applyFinancialTextRules(upper(value)));
}

export function inlineHasContent(run: InlineSpec): boolean {
  switch (run.type) {
    case "text":
      return run.text.trim().length > 0;
    case "strong":
    case "emph":
    case "sup":
    case "link":
    case "span":
      return run.runs.some(inlineHasContent);
    case "pageNumber":
    case "totalPages":
    case "pageRef":
      return true;
    default:
      return assertNever(run, "inline");
  }
}

export function assertNonEmptyInlines(input: unknown, astPath: string): readonly InlineSpec[] {
  const runs = normalizeFinancialInlines(input, astPath);
  if (!runs.some(inlineHasContent)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid inline content at \`${astPath}\`: expected non-empty content`,
      { astPath },
    );
  }
  return runs;
}

export function assertNoNestedLinks(runs: readonly InlineSpec[], astPath: string): void {
  for (let idx = 0; idx < runs.length; idx += 1) {
    const run = runs[idx];
    if (run === undefined) {
      continue;
    }
    const runPath = `${astPath}[${String(idx)}]`;
    switch (run.type) {
      case "link":
        throw new F10Error(
          "INVALID_VALUE",
          `nested link inline is not allowed inside clickable container at \`${runPath}\``,
          { astPath: runPath },
        );
      case "strong":
      case "emph":
      case "sup":
      case "span":
        assertNoNestedLinks(run.runs, `${runPath}.runs`);
        break;
      case "text":
      case "pageNumber":
      case "totalPages":
      case "pageRef":
        break;
      default:
        assertNever(run, "inline", runPath);
    }
  }
}

export function assertValidPageIdTarget(value: unknown, astPath: string): string {
  if (typeof value !== "string" || value.length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid page target at \`${astPath}\`: expected non-empty Page.id string`,
      { astPath },
    );
  }
  if (hasControlChar(value)) {
    throw new F10Error(
      "CONTROL_CHARACTER",
      `invalid page target at \`${astPath}\`: must not contain control characters`,
      { astPath },
    );
  }
  if (value.includes("#")) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid page target \`${value}\` at \`${astPath}\`: omit \`#\`; pass bare Page.id`,
      { astPath },
    );
  }
  if (WHITESPACE_RE.test(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid page target \`${value}\` at \`${astPath}\`: must not contain whitespace`,
      { astPath },
    );
  }
  return value;
}
