import { F10Error, formatMapKey, normalizeFiniteNumber } from "f10-engine";
import type {
  ChartCompactThresholdsSpec,
  ChartMinPlotSizeSpec,
  ChartThemeSpec,
  ChartTypographyScaleSpec,
  ChartTypographySpec,
  EdgesSpec,
  FillSpec,
  GradientPointSpec,
  GradientStopSpec,
  TableBorderSpec,
  TableStyleSpec,
  TextAlign,
  TextStyleSpec,
  ThemeSpec,
} from "f10-engine";

import { defineDataProperty, getOwnProp, isPlainRecord } from "./text.js";
import dark16x9Raw from "./themes/consulting-16x9-dark.json" with { type: "json" };
import light16x9Raw from "./themes/consulting-16x9-light.json" with { type: "json" };
import dark4x5Raw from "./themes/consulting-4x5-dark.json" with { type: "json" };
import light4x5Raw from "./themes/consulting-4x5-light.json" with { type: "json" };
import type { ConsultingColorToken, ConsultingFormat } from "./tokens.js";
import { resolveFormatProfile } from "./tokens.js";

const HEX_LITERAL_RE = /^#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?$/;

const THEME_KEYS: ReadonlySet<string> = new Set([
  "colors",
  "fonts",
  "textStyles",
  "tableStyles",
  "chart",
]);

const TEXT_STYLE_KEYS: ReadonlySet<string> = new Set([
  "fontRole",
  "size",
  "weight",
  "italic",
  "leading",
  "letterSpacing",
  "color",
  "strongWeight",
  "strongColor",
  "linkColor",
  "linkUnderline",
  "tnum",
]);

const EDGES_KEYS: ReadonlySet<string> = new Set(["top", "right", "bottom", "left"]);

const SOLID_FILL_KEYS: ReadonlySet<string> = new Set(["type", "color"]);
const LINEAR_GRADIENT_KEYS: ReadonlySet<string> = new Set(["type", "start", "end", "stops"]);
const GRADIENT_POINT_KEYS: ReadonlySet<string> = new Set(["x", "y"]);
const GRADIENT_STOP_KEYS: ReadonlySet<string> = new Set(["offset", "color"]);

const SIMPLE_BORDER_KEYS: ReadonlySet<string> = new Set(["type", "weight", "color"]);
const DOUBLE_BORDER_KEYS: ReadonlySet<string> = new Set(["type", "weight", "gap", "color"]);

const TABLE_STYLE_KEYS: ReadonlySet<string> = new Set([
  "cellPadding",
  "headerPadding",
  "valign",
  "headerValign",
  "sectionValign",
  "subtotalValign",
  "totalValign",
  "textStyle",
  "headerTextStyle",
  "sectionTextStyle",
  "subtotalTextStyle",
  "totalTextStyle",
  "baseFill",
  "headerFill",
  "stripeFill",
  "sectionFill",
  "subtotalFill",
  "totalFill",
  "topRule",
  "bottomRule",
  "headerRowRule",
  "headerBottom",
  "rowRule",
  "sectionTop",
  "sectionBottom",
  "subtotalTop",
  "subtotalBottom",
  "totalTop",
  "totalBottom",
  "colRule",
]);

const CHART_THEME_KEYS: ReadonlySet<string> = new Set([
  "fontRole",
  "series",
  "actualColor",
  "forecastColor",
  "positiveColor",
  "negativeColor",
  "mutedBarColor",
  "axisColor",
  "gridColor",
  "labelColor",
  "mutedLabelColor",
  "forecastZoneFill",
  "legendCardFill",
  "legendCardBorder",
  "calloutFill",
  "referenceLineColor",
  "markerHaloColor",
  "compactThresholds",
  "minPlotSize",
  "typography",
]);

const COMPACT_THRESHOLD_KEYS: ReadonlySet<string> = new Set(["narrowWidth", "shortHeight"]);
const MIN_PLOT_SIZE_KEYS: ReadonlySet<string> = new Set(["width", "height"]);
const CHART_TYPOGRAPHY_KEYS: ReadonlySet<string> = new Set(["regular", "compact"]);
const CHART_TYPOGRAPHY_SCALE_KEYS: ReadonlySet<string> = new Set([
  "tickSize",
  "axisLabelSize",
  "valueSize",
  "legendSize",
]);

function joinPath(parent: string, key: string): string {
  return parent.length === 0 ? key : `${parent}.${key}`;
}

function expectObject(value: unknown, astPath: string): object {
  if (!isPlainRecord(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid theme JSON at \`${astPath}\`: expected object`,
      astPath.length > 0 ? { astPath } : undefined,
    );
  }
  return value;
}

function assertAllowedKeys(obj: object, allowed: ReadonlySet<string>, astPath: string): void {
  for (const key of Object.keys(obj)) {
    if (!allowed.has(key)) {
      const keyPath = joinPath(astPath, key);
      throw new F10Error("INVALID_VALUE", `unknown theme JSON key \`${key}\` at \`${keyPath}\``, {
        astPath: keyPath,
      });
    }
  }
}

function expectString(value: unknown, astPath: string): string {
  if (typeof value !== "string") {
    throw new F10Error("INVALID_VALUE", `invalid theme JSON at \`${astPath}\`: expected string`, {
      astPath,
    });
  }
  return value;
}

function expectOptionalString(obj: object, key: string, parentPath: string): string | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  return expectString(raw, joinPath(parentPath, key));
}

function expectNumber(value: unknown, astPath: string): number {
  if (typeof value !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid theme JSON at \`${astPath}\`: expected finite number`,
      { astPath },
    );
  }
  return normalizeFiniteNumber(value, astPath);
}

function expectOptionalNumber(obj: object, key: string, parentPath: string): number | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  return expectNumber(raw, joinPath(parentPath, key));
}

function expectOptionalBoolean(obj: object, key: string, parentPath: string): boolean | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  if (typeof raw !== "boolean") {
    const astPath = joinPath(parentPath, key);
    throw new F10Error("INVALID_VALUE", `invalid theme JSON at \`${astPath}\`: expected boolean`, {
      astPath,
    });
  }
  return raw;
}

function expectStringArray(value: unknown, astPath: string): readonly string[] {
  if (!Array.isArray(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid theme JSON at \`${astPath}\`: expected string array`,
      { astPath },
    );
  }
  const out: string[] = [];
  for (let idx = 0; idx < value.length; idx += 1) {
    out.push(expectString(value[idx], `${astPath}[${String(idx)}]`));
  }
  return out;
}

function expectOptionalTextAlign(
  obj: object,
  key: string,
  parentPath: string,
): TextAlign | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  if (raw === "start" || raw === "center" || raw === "end") {
    return raw;
  }
  const astPath = joinPath(parentPath, key);
  throw new F10Error(
    "INVALID_VALUE",
    `invalid theme JSON at \`${astPath}\`: expected "start" | "center" | "end"`,
    { astPath },
  );
}

function parseEdges(raw: unknown, astPath: string): EdgesSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, EDGES_KEYS, astPath);
  return {
    top: expectNumber(getOwnProp(obj, "top"), joinPath(astPath, "top")),
    right: expectNumber(getOwnProp(obj, "right"), joinPath(astPath, "right")),
    bottom: expectNumber(getOwnProp(obj, "bottom"), joinPath(astPath, "bottom")),
    left: expectNumber(getOwnProp(obj, "left"), joinPath(astPath, "left")),
  };
}

function parseGradientPoint(raw: unknown, astPath: string): GradientPointSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, GRADIENT_POINT_KEYS, astPath);
  return {
    x: expectNumber(getOwnProp(obj, "x"), joinPath(astPath, "x")),
    y: expectNumber(getOwnProp(obj, "y"), joinPath(astPath, "y")),
  };
}

function parseGradientStop(raw: unknown, astPath: string): GradientStopSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, GRADIENT_STOP_KEYS, astPath);
  return {
    offset: expectNumber(getOwnProp(obj, "offset"), joinPath(astPath, "offset")),
    color: expectString(getOwnProp(obj, "color"), joinPath(astPath, "color")),
  };
}

function parseFill(raw: unknown, astPath: string): FillSpec {
  const obj = expectObject(raw, astPath);
  const typeTag = expectString(getOwnProp(obj, "type"), joinPath(astPath, "type"));
  if (typeTag === "solid") {
    assertAllowedKeys(obj, SOLID_FILL_KEYS, astPath);
    return {
      type: "solid",
      color: expectString(getOwnProp(obj, "color"), joinPath(astPath, "color")),
    };
  }
  if (typeTag === "linearGradient") {
    assertAllowedKeys(obj, LINEAR_GRADIENT_KEYS, astPath);
    const stopsPath = joinPath(astPath, "stops");
    const rawStops = getOwnProp(obj, "stops");
    if (!Array.isArray(rawStops)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid theme JSON at \`${stopsPath}\`: expected array`,
        { astPath: stopsPath },
      );
    }
    const stops: GradientStopSpec[] = [];
    for (let idx = 0; idx < rawStops.length; idx += 1) {
      stops.push(parseGradientStop(rawStops[idx], `${stopsPath}[${String(idx)}]`));
    }
    return {
      type: "linearGradient",
      start: parseGradientPoint(getOwnProp(obj, "start"), joinPath(astPath, "start")),
      end: parseGradientPoint(getOwnProp(obj, "end"), joinPath(astPath, "end")),
      stops,
    };
  }
  const typePath = joinPath(astPath, "type");
  throw new F10Error(
    "INVALID_VALUE",
    `invalid theme JSON fill type \`${typeTag}\` at \`${typePath}\``,
    { astPath: typePath },
  );
}

function parseOptionalFill(obj: object, key: string, parentPath: string): FillSpec | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  return parseFill(raw, joinPath(parentPath, key));
}

function parseTableBorder(raw: unknown, astPath: string): TableBorderSpec {
  const obj = expectObject(raw, astPath);
  const typeTag = expectString(getOwnProp(obj, "type"), joinPath(astPath, "type"));
  if (typeTag === "solid" || typeTag === "dashed" || typeTag === "dotted") {
    assertAllowedKeys(obj, SIMPLE_BORDER_KEYS, astPath);
    return {
      type: typeTag,
      weight: expectNumber(getOwnProp(obj, "weight"), joinPath(astPath, "weight")),
      color: expectString(getOwnProp(obj, "color"), joinPath(astPath, "color")),
    };
  }
  if (typeTag === "double") {
    assertAllowedKeys(obj, DOUBLE_BORDER_KEYS, astPath);
    return {
      type: "double",
      weight: expectNumber(getOwnProp(obj, "weight"), joinPath(astPath, "weight")),
      gap: expectNumber(getOwnProp(obj, "gap"), joinPath(astPath, "gap")),
      color: expectString(getOwnProp(obj, "color"), joinPath(astPath, "color")),
    };
  }
  const typePath = joinPath(astPath, "type");
  throw new F10Error(
    "INVALID_VALUE",
    `invalid theme JSON border type \`${typeTag}\` at \`${typePath}\``,
    { astPath: typePath },
  );
}

function parseOptionalBorder(
  obj: object,
  key: string,
  parentPath: string,
): TableBorderSpec | undefined {
  const raw = getOwnProp(obj, key);
  if (raw === undefined) {
    return undefined;
  }
  return parseTableBorder(raw, joinPath(parentPath, key));
}

function parseColors(raw: unknown, astPath: string): Readonly<Record<string, string>> {
  const obj = expectObject(raw, astPath);
  const out: Record<string, string> = {};
  for (const [key, entry] of Object.entries(obj)) {
    const entryPath = formatMapKey(astPath, key);
    if (key.startsWith("#")) {
      throw new F10Error(
        "INVALID_COLOR",
        `color token key \`${key}\` at \`${entryPath}\` must not start with \`#\``,
        { astPath: entryPath },
      );
    }
    const hex = expectString(entry, entryPath);
    if (!HEX_LITERAL_RE.test(hex)) {
      throw new F10Error(
        "INVALID_COLOR",
        `invalid hex color \`${hex}\` at \`${entryPath}\`: expected #RRGGBB or #RRGGBBAA`,
        { astPath: entryPath },
      );
    }
    defineDataProperty(out, key, hex);
  }
  return out;
}

function parseFonts(raw: unknown, astPath: string): Readonly<Record<string, readonly string[]>> {
  const obj = expectObject(raw, astPath);
  const out: Record<string, readonly string[]> = {};
  for (const [key, entry] of Object.entries(obj)) {
    defineDataProperty(out, key, expectStringArray(entry, formatMapKey(astPath, key)));
  }
  return out;
}

function parseTextStyle(raw: unknown, astPath: string): TextStyleSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, TEXT_STYLE_KEYS, astPath);
  const fontRole = expectString(getOwnProp(obj, "fontRole"), joinPath(astPath, "fontRole"));
  const size = expectNumber(getOwnProp(obj, "size"), joinPath(astPath, "size"));
  const weight = expectNumber(getOwnProp(obj, "weight"), joinPath(astPath, "weight"));
  const italic = expectOptionalBoolean(obj, "italic", astPath);
  const leading = expectNumber(getOwnProp(obj, "leading"), joinPath(astPath, "leading"));
  const letterSpacing = expectOptionalNumber(obj, "letterSpacing", astPath);
  const color = expectString(getOwnProp(obj, "color"), joinPath(astPath, "color"));
  const strongWeight = expectOptionalNumber(obj, "strongWeight", astPath);
  const strongColor = expectOptionalString(obj, "strongColor", astPath);
  const linkColor = expectOptionalString(obj, "linkColor", astPath);
  const linkUnderline = expectOptionalBoolean(obj, "linkUnderline", astPath);
  const tnum = expectOptionalBoolean(obj, "tnum", astPath);

  return {
    fontRole,
    size,
    weight,
    ...(italic !== undefined ? { italic } : {}),
    leading,
    ...(letterSpacing !== undefined ? { letterSpacing } : {}),
    color,
    ...(strongWeight !== undefined ? { strongWeight } : {}),
    ...(strongColor !== undefined ? { strongColor } : {}),
    ...(linkColor !== undefined ? { linkColor } : {}),
    ...(linkUnderline !== undefined ? { linkUnderline } : {}),
    ...(tnum !== undefined ? { tnum } : {}),
  };
}

function parseTableStyle(raw: unknown, astPath: string): TableStyleSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, TABLE_STYLE_KEYS, astPath);
  const cellPadding = parseEdges(getOwnProp(obj, "cellPadding"), joinPath(astPath, "cellPadding"));
  const rawHeaderPadding = getOwnProp(obj, "headerPadding");
  const headerPadding =
    rawHeaderPadding !== undefined
      ? parseEdges(rawHeaderPadding, joinPath(astPath, "headerPadding"))
      : undefined;
  const valign = expectOptionalTextAlign(obj, "valign", astPath);
  const headerValign = expectOptionalTextAlign(obj, "headerValign", astPath);
  const sectionValign = expectOptionalTextAlign(obj, "sectionValign", astPath);
  const subtotalValign = expectOptionalTextAlign(obj, "subtotalValign", astPath);
  const totalValign = expectOptionalTextAlign(obj, "totalValign", astPath);
  const textStyle = expectString(getOwnProp(obj, "textStyle"), joinPath(astPath, "textStyle"));

  const out: {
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
  } = {
    cellPadding,
    ...(headerPadding !== undefined ? { headerPadding } : {}),
    ...(valign !== undefined ? { valign } : {}),
    ...(headerValign !== undefined ? { headerValign } : {}),
    ...(sectionValign !== undefined ? { sectionValign } : {}),
    ...(subtotalValign !== undefined ? { subtotalValign } : {}),
    ...(totalValign !== undefined ? { totalValign } : {}),
    textStyle,
  };

  const headerTextStyle = expectOptionalString(obj, "headerTextStyle", astPath);
  if (headerTextStyle !== undefined) out.headerTextStyle = headerTextStyle;
  const sectionTextStyle = expectOptionalString(obj, "sectionTextStyle", astPath);
  if (sectionTextStyle !== undefined) out.sectionTextStyle = sectionTextStyle;
  const subtotalTextStyle = expectOptionalString(obj, "subtotalTextStyle", astPath);
  if (subtotalTextStyle !== undefined) out.subtotalTextStyle = subtotalTextStyle;
  const totalTextStyle = expectOptionalString(obj, "totalTextStyle", astPath);
  if (totalTextStyle !== undefined) out.totalTextStyle = totalTextStyle;

  const baseFill = parseOptionalFill(obj, "baseFill", astPath);
  if (baseFill !== undefined) out.baseFill = baseFill;
  const headerFill = parseOptionalFill(obj, "headerFill", astPath);
  if (headerFill !== undefined) out.headerFill = headerFill;
  const stripeFill = parseOptionalFill(obj, "stripeFill", astPath);
  if (stripeFill !== undefined) out.stripeFill = stripeFill;
  const sectionFill = parseOptionalFill(obj, "sectionFill", astPath);
  if (sectionFill !== undefined) out.sectionFill = sectionFill;
  const subtotalFill = parseOptionalFill(obj, "subtotalFill", astPath);
  if (subtotalFill !== undefined) out.subtotalFill = subtotalFill;
  const totalFill = parseOptionalFill(obj, "totalFill", astPath);
  if (totalFill !== undefined) out.totalFill = totalFill;

  const topRule = parseOptionalBorder(obj, "topRule", astPath);
  if (topRule !== undefined) out.topRule = topRule;
  const bottomRule = parseOptionalBorder(obj, "bottomRule", astPath);
  if (bottomRule !== undefined) out.bottomRule = bottomRule;
  const headerRowRule = parseOptionalBorder(obj, "headerRowRule", astPath);
  if (headerRowRule !== undefined) out.headerRowRule = headerRowRule;
  const headerBottom = parseOptionalBorder(obj, "headerBottom", astPath);
  if (headerBottom !== undefined) out.headerBottom = headerBottom;
  const rowRule = parseOptionalBorder(obj, "rowRule", astPath);
  if (rowRule !== undefined) out.rowRule = rowRule;
  const sectionTop = parseOptionalBorder(obj, "sectionTop", astPath);
  if (sectionTop !== undefined) out.sectionTop = sectionTop;
  const sectionBottom = parseOptionalBorder(obj, "sectionBottom", astPath);
  if (sectionBottom !== undefined) out.sectionBottom = sectionBottom;
  const subtotalTop = parseOptionalBorder(obj, "subtotalTop", astPath);
  if (subtotalTop !== undefined) out.subtotalTop = subtotalTop;
  const subtotalBottom = parseOptionalBorder(obj, "subtotalBottom", astPath);
  if (subtotalBottom !== undefined) out.subtotalBottom = subtotalBottom;
  const totalTop = parseOptionalBorder(obj, "totalTop", astPath);
  if (totalTop !== undefined) out.totalTop = totalTop;
  const totalBottom = parseOptionalBorder(obj, "totalBottom", astPath);
  if (totalBottom !== undefined) out.totalBottom = totalBottom;
  const colRule = parseOptionalBorder(obj, "colRule", astPath);
  if (colRule !== undefined) out.colRule = colRule;

  return out;
}

function parseCompactThresholds(raw: unknown, astPath: string): ChartCompactThresholdsSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, COMPACT_THRESHOLD_KEYS, astPath);
  return {
    narrowWidth: expectNumber(getOwnProp(obj, "narrowWidth"), joinPath(astPath, "narrowWidth")),
    shortHeight: expectNumber(getOwnProp(obj, "shortHeight"), joinPath(astPath, "shortHeight")),
  };
}

function parseMinPlotSize(raw: unknown, astPath: string): ChartMinPlotSizeSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, MIN_PLOT_SIZE_KEYS, astPath);
  return {
    width: expectNumber(getOwnProp(obj, "width"), joinPath(astPath, "width")),
    height: expectNumber(getOwnProp(obj, "height"), joinPath(astPath, "height")),
  };
}

function parseTypographyScale(raw: unknown, astPath: string): ChartTypographyScaleSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, CHART_TYPOGRAPHY_SCALE_KEYS, astPath);
  return {
    tickSize: expectNumber(getOwnProp(obj, "tickSize"), joinPath(astPath, "tickSize")),
    axisLabelSize: expectNumber(
      getOwnProp(obj, "axisLabelSize"),
      joinPath(astPath, "axisLabelSize"),
    ),
    valueSize: expectNumber(getOwnProp(obj, "valueSize"), joinPath(astPath, "valueSize")),
    legendSize: expectNumber(getOwnProp(obj, "legendSize"), joinPath(astPath, "legendSize")),
  };
}

function parseChartTypography(raw: unknown, astPath: string): ChartTypographySpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, CHART_TYPOGRAPHY_KEYS, astPath);
  return {
    regular: parseTypographyScale(getOwnProp(obj, "regular"), joinPath(astPath, "regular")),
    compact: parseTypographyScale(getOwnProp(obj, "compact"), joinPath(astPath, "compact")),
  };
}

function parseChartTheme(raw: unknown, astPath: string): ChartThemeSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, CHART_THEME_KEYS, astPath);
  return {
    fontRole: expectString(getOwnProp(obj, "fontRole"), joinPath(astPath, "fontRole")),
    series: expectStringArray(getOwnProp(obj, "series"), joinPath(astPath, "series")),
    actualColor: expectString(getOwnProp(obj, "actualColor"), joinPath(astPath, "actualColor")),
    forecastColor: expectString(
      getOwnProp(obj, "forecastColor"),
      joinPath(astPath, "forecastColor"),
    ),
    positiveColor: expectString(
      getOwnProp(obj, "positiveColor"),
      joinPath(astPath, "positiveColor"),
    ),
    negativeColor: expectString(
      getOwnProp(obj, "negativeColor"),
      joinPath(astPath, "negativeColor"),
    ),
    mutedBarColor: expectString(
      getOwnProp(obj, "mutedBarColor"),
      joinPath(astPath, "mutedBarColor"),
    ),
    axisColor: expectString(getOwnProp(obj, "axisColor"), joinPath(astPath, "axisColor")),
    gridColor: expectString(getOwnProp(obj, "gridColor"), joinPath(astPath, "gridColor")),
    labelColor: expectString(getOwnProp(obj, "labelColor"), joinPath(astPath, "labelColor")),
    mutedLabelColor: expectString(
      getOwnProp(obj, "mutedLabelColor"),
      joinPath(astPath, "mutedLabelColor"),
    ),
    forecastZoneFill: expectString(
      getOwnProp(obj, "forecastZoneFill"),
      joinPath(astPath, "forecastZoneFill"),
    ),
    legendCardFill: expectString(
      getOwnProp(obj, "legendCardFill"),
      joinPath(astPath, "legendCardFill"),
    ),
    legendCardBorder: expectString(
      getOwnProp(obj, "legendCardBorder"),
      joinPath(astPath, "legendCardBorder"),
    ),
    calloutFill: expectString(getOwnProp(obj, "calloutFill"), joinPath(astPath, "calloutFill")),
    referenceLineColor: expectString(
      getOwnProp(obj, "referenceLineColor"),
      joinPath(astPath, "referenceLineColor"),
    ),
    markerHaloColor: expectString(
      getOwnProp(obj, "markerHaloColor"),
      joinPath(astPath, "markerHaloColor"),
    ),
    compactThresholds: parseCompactThresholds(
      getOwnProp(obj, "compactThresholds"),
      joinPath(astPath, "compactThresholds"),
    ),
    minPlotSize: parseMinPlotSize(getOwnProp(obj, "minPlotSize"), joinPath(astPath, "minPlotSize")),
    typography: parseChartTypography(
      getOwnProp(obj, "typography"),
      joinPath(astPath, "typography"),
    ),
  };
}

function deepFreezeValue(value: unknown): void {
  if (typeof value !== "object" || value === null || Object.isFrozen(value)) {
    return;
  }
  if (Array.isArray(value)) {
    for (const item of value) {
      deepFreezeValue(item);
    }
    Object.freeze(value);
    return;
  }
  for (const entry of Object.values(value)) {
    deepFreezeValue(entry);
  }
  Object.freeze(value);
}

/**
 * Strictly validates an untyped JSON payload into a canonical, deeply frozen `ThemeSpec`
 * rejecting unknown keys, non-finite numbers, and non-hex color entries without type assertions.
 */
export function parseThemeJson(raw: unknown, astPath = "theme"): ThemeSpec {
  const obj = expectObject(raw, astPath);
  assertAllowedKeys(obj, THEME_KEYS, astPath);

  const colors = parseColors(getOwnProp(obj, "colors"), joinPath(astPath, "colors"));
  const fonts = parseFonts(getOwnProp(obj, "fonts"), joinPath(astPath, "fonts"));

  const textStylesPath = joinPath(astPath, "textStyles");
  const rawTextStyles = expectObject(getOwnProp(obj, "textStyles"), textStylesPath);
  const textStyles: Record<string, TextStyleSpec> = {};
  for (const [key, entry] of Object.entries(rawTextStyles)) {
    defineDataProperty(textStyles, key, parseTextStyle(entry, formatMapKey(textStylesPath, key)));
  }

  const tableStylesPath = joinPath(astPath, "tableStyles");
  const rawTableStyles = expectObject(getOwnProp(obj, "tableStyles"), tableStylesPath);
  const tableStyles: Record<string, TableStyleSpec> = {};
  for (const [key, entry] of Object.entries(rawTableStyles)) {
    defineDataProperty(
      tableStyles,
      key,
      parseTableStyle(entry, formatMapKey(tableStylesPath, key)),
    );
  }

  const rawChart = getOwnProp(obj, "chart");
  const parsed: ThemeSpec =
    rawChart !== undefined
      ? {
          colors,
          fonts,
          textStyles,
          tableStyles,
          chart: parseChartTheme(rawChart, joinPath(astPath, "chart")),
        }
      : { colors, fonts, textStyles, tableStyles };

  deepFreezeValue(parsed);
  return parsed;
}

function requireColorToken(
  colors: Readonly<Record<string, string>>,
  token: ConsultingColorToken,
  astPath: string,
): string {
  const value = getOwnProp(colors, token);
  if (typeof value !== "string") {
    const tokenPath = formatMapKey(astPath, token);
    throw new F10Error(
      "INVALID_COLOR",
      `missing required consulting color token \`${token}\` at \`${tokenPath}\``,
      { astPath: tokenPath },
    );
  }
  return value;
}

function extractColorMap(
  themeSpec: ThemeSpec,
  astPath: string,
): Readonly<Record<ConsultingColorToken, string>> {
  const c = themeSpec.colors;
  const p = joinPath(astPath, "colors");
  return Object.freeze({
    canvas: requireColorToken(c, "canvas", p),
    surface: requireColorToken(c, "surface", p),
    cardFill: requireColorToken(c, "cardFill", p),
    ink: requireColorToken(c, "ink", p),
    body: requireColorToken(c, "body", p),
    lead: requireColorToken(c, "lead", p),
    muted: requireColorToken(c, "muted", p),
    primary: requireColorToken(c, "primary", p),
    secondary: requireColorToken(c, "secondary", p),
    accent: requireColorToken(c, "accent", p),
    positive: requireColorToken(c, "positive", p),
    negative: requireColorToken(c, "negative", p),
    warning: requireColorToken(c, "warning", p),
    benchmark: requireColorToken(c, "benchmark", p),
    actual: requireColorToken(c, "actual", p),
    forecast: requireColorToken(c, "forecast", p),
    series1: requireColorToken(c, "series1", p),
    series2: requireColorToken(c, "series2", p),
    series3: requireColorToken(c, "series3", p),
    series4: requireColorToken(c, "series4", p),
    series5: requireColorToken(c, "series5", p),
    brandRule: requireColorToken(c, "brandRule", p),
    borderStrong: requireColorToken(c, "borderStrong", p),
    borderLight: requireColorToken(c, "borderLight", p),
    forecastZone: requireColorToken(c, "forecastZone", p),
    legendFill: requireColorToken(c, "legendFill", p),
  });
}

export const CONSULTING_LIGHT_16X9: ThemeSpec = parseThemeJson(
  light16x9Raw,
  "consulting-16x9-light",
);

export const CONSULTING_DARK_16X9: ThemeSpec = parseThemeJson(dark16x9Raw, "consulting-16x9-dark");

export const CONSULTING_LIGHT_4X5: ThemeSpec = parseThemeJson(light4x5Raw, "consulting-4x5-light");

export const CONSULTING_DARK_4X5: ThemeSpec = parseThemeJson(dark4x5Raw, "consulting-4x5-dark");

export const CONSULTING_LIGHT_COLORS: Readonly<Record<ConsultingColorToken, string>> =
  extractColorMap(CONSULTING_LIGHT_16X9, "consulting-16x9-light");

export const CONSULTING_DARK_COLORS: Readonly<Record<ConsultingColorToken, string>> =
  extractColorMap(CONSULTING_DARK_16X9, "consulting-16x9-dark");

const THEMES_16X9 = Object.freeze({
  light: CONSULTING_LIGHT_16X9,
  dark: CONSULTING_DARK_16X9,
});

const THEMES_4X5 = Object.freeze({
  light: CONSULTING_LIGHT_4X5,
  dark: CONSULTING_DARK_4X5,
});

/**
 * Returns the frozen `{ light, dark }` canonical consulting theme pair for `format` (defaults to `"16:9"`).
 */
export function consultingThemes(format?: ConsultingFormat): {
  readonly light: ThemeSpec;
  readonly dark: ThemeSpec;
} {
  const profile = resolveFormatProfile(format);
  return profile.format === "4:5" ? THEMES_4X5 : THEMES_16X9;
}
