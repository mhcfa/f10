import { F10Error } from "./errors.js";
import type { EdgesInput, FillInput } from "./shorthands.js";
import { normalizeEdgesInput, normalizeFillInput } from "./shorthands.js";
import type {
  EdgesSpec,
  FillSpec,
  TableBorderSpec,
  TableStyleSpec,
  TextAlign,
  TextStyleSpec,
  ThemeSpec,
} from "./spec.js";
import {
  defineDataProperty,
  formatMapKey,
  normalizeFiniteNumber,
  normalizeTableBorderSpec,
} from "./validate.js";

export type TextStyleInput = TextStyleSpec;

export interface TextStylePatch {
  readonly fontRole?: string;
  readonly size?: number;
  readonly weight?: number;
  readonly italic?: boolean | null;
  readonly leading?: number;
  readonly letterSpacing?: number | null;
  readonly color?: string;
  readonly strongWeight?: number | null;
  readonly strongColor?: string | null;
  readonly linkColor?: string | null;
  readonly linkUnderline?: boolean | null;
  readonly tnum?: boolean | null;
}

export interface TableStyleInput {
  readonly cellPadding: EdgesInput;
  readonly headerPadding?: EdgesInput;
  readonly valign?: TextAlign;
  readonly headerValign?: TextAlign;
  readonly sectionValign?: TextAlign;
  readonly subtotalValign?: TextAlign;
  readonly totalValign?: TextAlign;
  readonly textStyle: string;
  readonly headerTextStyle?: string;
  readonly sectionTextStyle?: string;
  readonly subtotalTextStyle?: string;
  readonly totalTextStyle?: string;
  readonly baseFill?: FillInput;
  readonly headerFill?: FillInput;
  readonly stripeFill?: FillInput;
  readonly sectionFill?: FillInput;
  readonly subtotalFill?: FillInput;
  readonly totalFill?: FillInput;
  readonly topRule?: TableBorderSpec;
  readonly bottomRule?: TableBorderSpec;
  readonly headerRowRule?: TableBorderSpec;
  readonly headerBottom?: TableBorderSpec;
  readonly rowRule?: TableBorderSpec;
  readonly sectionTop?: TableBorderSpec;
  readonly sectionBottom?: TableBorderSpec;
  readonly subtotalTop?: TableBorderSpec;
  readonly subtotalBottom?: TableBorderSpec;
  readonly totalTop?: TableBorderSpec;
  readonly totalBottom?: TableBorderSpec;
  readonly colRule?: TableBorderSpec;
}

export interface TableStylePatch {
  readonly cellPadding?: EdgesInput;
  readonly headerPadding?: EdgesInput | null;
  readonly valign?: TextAlign | null;
  readonly headerValign?: TextAlign | null;
  readonly sectionValign?: TextAlign | null;
  readonly subtotalValign?: TextAlign | null;
  readonly totalValign?: TextAlign | null;
  readonly textStyle?: string;
  readonly headerTextStyle?: string | null;
  readonly sectionTextStyle?: string | null;
  readonly subtotalTextStyle?: string | null;
  readonly totalTextStyle?: string | null;
  readonly baseFill?: FillInput | null;
  readonly headerFill?: FillInput | null;
  readonly stripeFill?: FillInput | null;
  readonly sectionFill?: FillInput | null;
  readonly subtotalFill?: FillInput | null;
  readonly totalFill?: FillInput | null;
  readonly topRule?: TableBorderSpec | null;
  readonly bottomRule?: TableBorderSpec | null;
  readonly headerRowRule?: TableBorderSpec | null;
  readonly headerBottom?: TableBorderSpec | null;
  readonly rowRule?: TableBorderSpec | null;
  readonly sectionTop?: TableBorderSpec | null;
  readonly sectionBottom?: TableBorderSpec | null;
  readonly subtotalTop?: TableBorderSpec | null;
  readonly subtotalBottom?: TableBorderSpec | null;
  readonly totalTop?: TableBorderSpec | null;
  readonly totalBottom?: TableBorderSpec | null;
  readonly colRule?: TableBorderSpec | null;
}

export interface ThemeInput {
  readonly colors: Readonly<Record<string, string>>;
  readonly fonts: Readonly<Record<string, readonly string[]>>;
  readonly textStyles: Readonly<Record<string, TextStyleInput>>;
  readonly tableStyles?: Readonly<Record<string, TableStyleInput>>;
}

export interface ThemePatch {
  readonly colors?: Readonly<Record<string, string>>;
  readonly fonts?: Readonly<Record<string, readonly string[]>>;
  readonly textStyles?: Readonly<Record<string, TextStylePatch>>;
  readonly tableStyles?: Readonly<Record<string, TableStylePatch>>;
}

type CheckedDraft<Spec extends object, Draft extends object> = [keyof Spec] extends [keyof Draft]
  ? Draft
  : never;

type NullFieldPolicy = "clear" | "forbid";

type MutableTheme = CheckedDraft<
  ThemeSpec,
  {
    colors: Record<string, string>;
    fonts: Record<string, string[]>;
    textStyles: Record<string, TextStyleSpec>;
    tableStyles: Record<string, TableStyleSpec>;
  }
>;

type MutableTextStyle = CheckedDraft<
  TextStyleSpec,
  {
    fontRole: string;
    size: number;
    weight: number;
    italic?: boolean;
    leading: number;
    letterSpacing?: number;
    color: string;
    strongWeight?: number;
    strongColor?: string;
    linkColor?: string;
    linkUnderline?: boolean;
    tnum?: boolean;
  }
>;

type MutableTableStyle = CheckedDraft<
  TableStyleSpec,
  {
    cellPadding: EdgesSpec;
    headerPadding?: EdgesSpec;
    valign?: TextAlign;
    headerValign?: TextAlign;
    sectionValign?: TextAlign;
    subtotalValign?: TextAlign;
    totalValign?: TextAlign;
    textStyle: string;
    headerTextStyle?: string;
    sectionTextStyle?: string;
    subtotalTextStyle?: string;
    totalTextStyle?: string;
    baseFill?: FillSpec;
    headerFill?: FillSpec;
    stripeFill?: FillSpec;
    sectionFill?: FillSpec;
    subtotalFill?: FillSpec;
    totalFill?: FillSpec;
    topRule?: TableBorderSpec;
    bottomRule?: TableBorderSpec;
    headerRowRule?: TableBorderSpec;
    headerBottom?: TableBorderSpec;
    rowRule?: TableBorderSpec;
    sectionTop?: TableBorderSpec;
    sectionBottom?: TableBorderSpec;
    subtotalTop?: TableBorderSpec;
    subtotalBottom?: TableBorderSpec;
    totalTop?: TableBorderSpec;
    totalBottom?: TableBorderSpec;
    colRule?: TableBorderSpec;
  }
>;

function rejectForbiddenNull(astPath: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    `invalid value at \`${astPath}\`: null is only allowed in extendTheme patches`,
    { astPath },
  );
}

function resolveRequiredField<T>(
  baseValue: T | undefined,
  patchValue: T | undefined,
  fieldName: string,
  stylePath: string,
): T | undefined {
  const rawPatch: unknown = patchValue;
  if (rawPatch === null) {
    const astPath = `${stylePath}.${fieldName}`;
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: required field \`${fieldName}\` cannot be null`,
      { astPath },
    );
  }
  return patchValue !== undefined ? patchValue : baseValue;
}

function mergeOptionalValue<T>(
  baseValue: T | undefined,
  patchValue: T | null | undefined,
  nullPolicy: NullFieldPolicy,
  astPath: string,
): T | undefined {
  if (patchValue === null) {
    if (nullPolicy === "forbid") {
      rejectForbiddenNull(astPath);
    }
    return undefined;
  }
  if (patchValue !== undefined) {
    return patchValue;
  }
  return baseValue;
}

function buildTextStyle(
  base: TextStyleSpec | undefined,
  patch: TextStylePatch,
  styleKey: string,
  astPath: string,
  nullPolicy: NullFieldPolicy,
): TextStyleSpec {
  const fontRole = resolveRequiredField(base?.fontRole, patch.fontRole, "fontRole", astPath);
  const size = resolveRequiredField(base?.size, patch.size, "size", astPath);
  const weight = resolveRequiredField(base?.weight, patch.weight, "weight", astPath);
  const leading = resolveRequiredField(base?.leading, patch.leading, "leading", astPath);
  const color = resolveRequiredField(base?.color, patch.color, "color", astPath);

  if (base === undefined) {
    const missing: string[] = [];
    if (fontRole === undefined) missing.push("fontRole");
    if (size === undefined) missing.push("size");
    if (weight === undefined) missing.push("weight");
    if (leading === undefined) missing.push("leading");
    if (color === undefined) missing.push("color");
    if (missing.length > 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `new textStyle \`${styleKey}\` at \`${astPath}\` is missing required field(s): ${missing.join(", ")}`,
        { astPath },
      );
    }
  }

  if (
    fontRole === undefined ||
    size === undefined ||
    weight === undefined ||
    leading === undefined ||
    color === undefined
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `textStyle \`${styleKey}\` at \`${astPath}\` is missing required fields`,
      { astPath },
    );
  }

  const out: MutableTextStyle = {
    fontRole,
    size: normalizeFiniteNumber(size, `${astPath}.size`),
    weight: normalizeFiniteNumber(weight, `${astPath}.weight`),
    leading: normalizeFiniteNumber(leading, `${astPath}.leading`),
    color,
  };

  const italic = mergeOptionalValue(base?.italic, patch.italic, nullPolicy, `${astPath}.italic`);
  if (italic !== undefined) out.italic = italic;

  const letterSpacing = mergeOptionalValue(
    base?.letterSpacing,
    patch.letterSpacing,
    nullPolicy,
    `${astPath}.letterSpacing`,
  );
  if (letterSpacing !== undefined) {
    out.letterSpacing = normalizeFiniteNumber(letterSpacing, `${astPath}.letterSpacing`);
  }

  const strongWeight = mergeOptionalValue(
    base?.strongWeight,
    patch.strongWeight,
    nullPolicy,
    `${astPath}.strongWeight`,
  );
  if (strongWeight !== undefined) {
    out.strongWeight = normalizeFiniteNumber(strongWeight, `${astPath}.strongWeight`);
  }

  const strongColor = mergeOptionalValue(
    base?.strongColor,
    patch.strongColor,
    nullPolicy,
    `${astPath}.strongColor`,
  );
  if (strongColor !== undefined) out.strongColor = strongColor;

  const linkColor = mergeOptionalValue(
    base?.linkColor,
    patch.linkColor,
    nullPolicy,
    `${astPath}.linkColor`,
  );
  if (linkColor !== undefined) out.linkColor = linkColor;

  const linkUnderline = mergeOptionalValue(
    base?.linkUnderline,
    patch.linkUnderline,
    nullPolicy,
    `${astPath}.linkUnderline`,
  );
  if (linkUnderline !== undefined) out.linkUnderline = linkUnderline;

  const tnum = mergeOptionalValue(base?.tnum, patch.tnum, nullPolicy, `${astPath}.tnum`);
  if (tnum !== undefined) out.tnum = tnum;

  return out;
}

function mergeOptionalEdges(
  baseValue: EdgesSpec | undefined,
  patchValue: EdgesInput | null | undefined,
  nullPolicy: NullFieldPolicy,
  astPath: string,
): EdgesSpec | undefined {
  if (patchValue === null) {
    if (nullPolicy === "forbid") {
      rejectForbiddenNull(astPath);
    }
    return undefined;
  }
  if (patchValue !== undefined) {
    return normalizeEdgesInput(patchValue, astPath);
  }
  if (baseValue !== undefined) {
    return { ...baseValue };
  }
  return undefined;
}

function mergeOptionalFill(
  baseValue: FillSpec | undefined,
  patchValue: FillInput | null | undefined,
  nullPolicy: NullFieldPolicy,
  astPath: string,
): FillSpec | undefined {
  if (patchValue === null) {
    if (nullPolicy === "forbid") {
      rejectForbiddenNull(astPath);
    }
    return undefined;
  }
  if (patchValue !== undefined) {
    return normalizeFillInput(patchValue, astPath);
  }
  if (baseValue !== undefined) {
    return normalizeFillInput(baseValue, astPath);
  }
  return undefined;
}

function mergeOptionalBorder(
  baseValue: TableBorderSpec | undefined,
  patchValue: TableBorderSpec | null | undefined,
  nullPolicy: NullFieldPolicy,
  astPath: string,
): TableBorderSpec | undefined {
  if (patchValue === null) {
    if (nullPolicy === "forbid") {
      rejectForbiddenNull(astPath);
    }
    return undefined;
  }
  if (patchValue !== undefined) {
    return normalizeTableBorderSpec(patchValue, astPath);
  }
  if (baseValue !== undefined) {
    return normalizeTableBorderSpec(baseValue, astPath);
  }
  return undefined;
}

function buildTableStyle(
  base: TableStyleSpec | undefined,
  patch: TableStylePatch,
  styleKey: string,
  astPath: string,
  nullPolicy: NullFieldPolicy,
): TableStyleSpec {
  const cellPaddingInput = resolveRequiredField<EdgesInput>(
    base?.cellPadding,
    patch.cellPadding,
    "cellPadding",
    astPath,
  );
  const textStyle = resolveRequiredField(base?.textStyle, patch.textStyle, "textStyle", astPath);

  if (base === undefined) {
    const missing: string[] = [];
    if (cellPaddingInput === undefined) missing.push("cellPadding");
    if (textStyle === undefined) missing.push("textStyle");
    if (missing.length > 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `new tableStyle \`${styleKey}\` at \`${astPath}\` is missing required field(s): ${missing.join(", ")}`,
        { astPath },
      );
    }
  }

  if (cellPaddingInput === undefined || textStyle === undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      `tableStyle \`${styleKey}\` at \`${astPath}\` is missing required fields`,
      { astPath },
    );
  }

  const out: MutableTableStyle = {
    cellPadding: normalizeEdgesInput(cellPaddingInput, `${astPath}.cellPadding`),
    textStyle,
  };

  const headerPadding = mergeOptionalEdges(
    base?.headerPadding,
    patch.headerPadding,
    nullPolicy,
    `${astPath}.headerPadding`,
  );
  if (headerPadding !== undefined) out.headerPadding = headerPadding;

  const valign = mergeOptionalValue(base?.valign, patch.valign, nullPolicy, `${astPath}.valign`);
  if (valign !== undefined) out.valign = valign;
  const headerValign = mergeOptionalValue(
    base?.headerValign,
    patch.headerValign,
    nullPolicy,
    `${astPath}.headerValign`,
  );
  if (headerValign !== undefined) out.headerValign = headerValign;
  const sectionValign = mergeOptionalValue(
    base?.sectionValign,
    patch.sectionValign,
    nullPolicy,
    `${astPath}.sectionValign`,
  );
  if (sectionValign !== undefined) out.sectionValign = sectionValign;
  const subtotalValign = mergeOptionalValue(
    base?.subtotalValign,
    patch.subtotalValign,
    nullPolicy,
    `${astPath}.subtotalValign`,
  );
  if (subtotalValign !== undefined) out.subtotalValign = subtotalValign;
  const totalValign = mergeOptionalValue(
    base?.totalValign,
    patch.totalValign,
    nullPolicy,
    `${astPath}.totalValign`,
  );
  if (totalValign !== undefined) out.totalValign = totalValign;

  const headerTextStyle = mergeOptionalValue(
    base?.headerTextStyle,
    patch.headerTextStyle,
    nullPolicy,
    `${astPath}.headerTextStyle`,
  );
  if (headerTextStyle !== undefined) out.headerTextStyle = headerTextStyle;
  const sectionTextStyle = mergeOptionalValue(
    base?.sectionTextStyle,
    patch.sectionTextStyle,
    nullPolicy,
    `${astPath}.sectionTextStyle`,
  );
  if (sectionTextStyle !== undefined) out.sectionTextStyle = sectionTextStyle;
  const subtotalTextStyle = mergeOptionalValue(
    base?.subtotalTextStyle,
    patch.subtotalTextStyle,
    nullPolicy,
    `${astPath}.subtotalTextStyle`,
  );
  if (subtotalTextStyle !== undefined) out.subtotalTextStyle = subtotalTextStyle;
  const totalTextStyle = mergeOptionalValue(
    base?.totalTextStyle,
    patch.totalTextStyle,
    nullPolicy,
    `${astPath}.totalTextStyle`,
  );
  if (totalTextStyle !== undefined) out.totalTextStyle = totalTextStyle;

  const baseFill = mergeOptionalFill(
    base?.baseFill,
    patch.baseFill,
    nullPolicy,
    `${astPath}.baseFill`,
  );
  if (baseFill !== undefined) out.baseFill = baseFill;
  const headerFill = mergeOptionalFill(
    base?.headerFill,
    patch.headerFill,
    nullPolicy,
    `${astPath}.headerFill`,
  );
  if (headerFill !== undefined) out.headerFill = headerFill;
  const stripeFill = mergeOptionalFill(
    base?.stripeFill,
    patch.stripeFill,
    nullPolicy,
    `${astPath}.stripeFill`,
  );
  if (stripeFill !== undefined) out.stripeFill = stripeFill;
  const sectionFill = mergeOptionalFill(
    base?.sectionFill,
    patch.sectionFill,
    nullPolicy,
    `${astPath}.sectionFill`,
  );
  if (sectionFill !== undefined) out.sectionFill = sectionFill;
  const subtotalFill = mergeOptionalFill(
    base?.subtotalFill,
    patch.subtotalFill,
    nullPolicy,
    `${astPath}.subtotalFill`,
  );
  if (subtotalFill !== undefined) out.subtotalFill = subtotalFill;
  const totalFill = mergeOptionalFill(
    base?.totalFill,
    patch.totalFill,
    nullPolicy,
    `${astPath}.totalFill`,
  );
  if (totalFill !== undefined) out.totalFill = totalFill;

  const topRule = mergeOptionalBorder(
    base?.topRule,
    patch.topRule,
    nullPolicy,
    `${astPath}.topRule`,
  );
  if (topRule !== undefined) out.topRule = topRule;
  const bottomRule = mergeOptionalBorder(
    base?.bottomRule,
    patch.bottomRule,
    nullPolicy,
    `${astPath}.bottomRule`,
  );
  if (bottomRule !== undefined) out.bottomRule = bottomRule;
  const headerRowRule = mergeOptionalBorder(
    base?.headerRowRule,
    patch.headerRowRule,
    nullPolicy,
    `${astPath}.headerRowRule`,
  );
  if (headerRowRule !== undefined) out.headerRowRule = headerRowRule;
  const headerBottom = mergeOptionalBorder(
    base?.headerBottom,
    patch.headerBottom,
    nullPolicy,
    `${astPath}.headerBottom`,
  );
  if (headerBottom !== undefined) out.headerBottom = headerBottom;
  const rowRule = mergeOptionalBorder(
    base?.rowRule,
    patch.rowRule,
    nullPolicy,
    `${astPath}.rowRule`,
  );
  if (rowRule !== undefined) out.rowRule = rowRule;
  const sectionTop = mergeOptionalBorder(
    base?.sectionTop,
    patch.sectionTop,
    nullPolicy,
    `${astPath}.sectionTop`,
  );
  if (sectionTop !== undefined) out.sectionTop = sectionTop;
  const sectionBottom = mergeOptionalBorder(
    base?.sectionBottom,
    patch.sectionBottom,
    nullPolicy,
    `${astPath}.sectionBottom`,
  );
  if (sectionBottom !== undefined) out.sectionBottom = sectionBottom;
  const subtotalTop = mergeOptionalBorder(
    base?.subtotalTop,
    patch.subtotalTop,
    nullPolicy,
    `${astPath}.subtotalTop`,
  );
  if (subtotalTop !== undefined) out.subtotalTop = subtotalTop;
  const subtotalBottom = mergeOptionalBorder(
    base?.subtotalBottom,
    patch.subtotalBottom,
    nullPolicy,
    `${astPath}.subtotalBottom`,
  );
  if (subtotalBottom !== undefined) out.subtotalBottom = subtotalBottom;
  const totalTop = mergeOptionalBorder(
    base?.totalTop,
    patch.totalTop,
    nullPolicy,
    `${astPath}.totalTop`,
  );
  if (totalTop !== undefined) out.totalTop = totalTop;
  const totalBottom = mergeOptionalBorder(
    base?.totalBottom,
    patch.totalBottom,
    nullPolicy,
    `${astPath}.totalBottom`,
  );
  if (totalBottom !== undefined) out.totalBottom = totalBottom;
  const colRule = mergeOptionalBorder(
    base?.colRule,
    patch.colRule,
    nullPolicy,
    `${astPath}.colRule`,
  );
  if (colRule !== undefined) out.colRule = colRule;

  return out;
}

function buildMutableTheme(input: ThemeInput): MutableTheme {
  const colors: Record<string, string> = {};
  for (const [key, value] of Object.entries(input.colors)) {
    if (value === undefined) continue;
    defineDataProperty(colors, key, value);
  }

  const fonts: Record<string, string[]> = {};
  for (const [role, stack] of Object.entries(input.fonts)) {
    if (stack === undefined) continue;
    defineDataProperty(fonts, role, [...stack]);
  }

  const textStyles: Record<string, TextStyleSpec> = {};
  for (const [key, style] of Object.entries(input.textStyles)) {
    if (style === undefined) continue;
    defineDataProperty(
      textStyles,
      key,
      buildTextStyle(undefined, style, key, formatMapKey("textStyles", key), "forbid"),
    );
  }

  const tableStyles: Record<string, TableStyleSpec> = {};
  if (input.tableStyles !== undefined) {
    for (const [key, style] of Object.entries(input.tableStyles)) {
      if (style === undefined) continue;
      defineDataProperty(
        tableStyles,
        key,
        buildTableStyle(undefined, style, key, formatMapKey("tableStyles", key), "forbid"),
      );
    }
  }

  return { colors, fonts, textStyles, tableStyles };
}

/**
 * Builds a canonical `ThemeSpec`, lowering `EdgesInput` and `FillInput` shorthands on `tableStyles`.
 */
export function theme(input: ThemeInput): ThemeSpec {
  return buildMutableTheme(input);
}

/**
 * Immutably derives a new `ThemeSpec` by merging `patch` onto `base`.
 *
 * Existing `textStyles` / `tableStyles` entries merge shallowly and strip optional properties
 * patched to `null`; newly added entries must provide all required fields.
 */
export function extendTheme(base: ThemeSpec, patch: ThemePatch): ThemeSpec {
  const next = buildMutableTheme(base);

  if (patch.colors !== undefined) {
    for (const [key, value] of Object.entries(patch.colors)) {
      if (value === undefined) continue;
      defineDataProperty(next.colors, key, value);
    }
  }

  if (patch.fonts !== undefined) {
    for (const [role, stack] of Object.entries(patch.fonts)) {
      if (stack === undefined) continue;
      defineDataProperty(next.fonts, role, [...stack]);
    }
  }

  if (patch.textStyles !== undefined) {
    for (const [key, stylePatch] of Object.entries(patch.textStyles)) {
      if (stylePatch === undefined) continue;
      const existing = Object.hasOwn(next.textStyles, key) ? next.textStyles[key] : undefined;
      defineDataProperty(
        next.textStyles,
        key,
        buildTextStyle(existing, stylePatch, key, formatMapKey("textStyles", key), "clear"),
      );
    }
  }

  if (patch.tableStyles !== undefined) {
    for (const [key, stylePatch] of Object.entries(patch.tableStyles)) {
      if (stylePatch === undefined) continue;
      const existing = Object.hasOwn(next.tableStyles, key) ? next.tableStyles[key] : undefined;
      defineDataProperty(
        next.tableStyles,
        key,
        buildTableStyle(existing, stylePatch, key, formatMapKey("tableStyles", key), "clear"),
      );
    }
  }

  return next;
}

/**
 * Immutably appends fallback font families to existing font roles without duplicating entries.
 *
 * Throws `F10Error("UNKNOWN_FONT_ROLE")` if a patched role does not exist on `base`.
 */
export function appendFallbackFonts(
  base: ThemeSpec,
  fallbacks: Readonly<Record<string, readonly string[]>>,
): ThemeSpec {
  const next = buildMutableTheme(base);

  for (const [role, extras] of Object.entries(fallbacks)) {
    if (extras === undefined) continue;
    const stack = Object.hasOwn(next.fonts, role) ? next.fonts[role] : undefined;
    if (stack === undefined) {
      throw new F10Error(
        "UNKNOWN_FONT_ROLE",
        `unknown font role \`${role}\` at \`${formatMapKey("fonts", role)}\``,
        { astPath: formatMapKey("fonts", role) },
      );
    }
    for (const family of extras) {
      if (!stack.includes(family)) {
        stack.push(family);
      }
    }
  }

  return next;
}
