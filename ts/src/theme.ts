import { F10Error } from "./errors.js";
import type { EdgesInput, FillInput } from "./shorthands.js";
import { normalizeEdgesInput, normalizeFillInput } from "./shorthands.js";
import type {
  ChartCompactThresholdsSpec,
  ChartLineWidthScaleSpec,
  ChartLineWidthsSpec,
  ChartMinPlotSizeSpec,
  ChartThemeSpec,
  ChartTypographyScaleSpec,
  ChartTypographySpec,
  EdgesSpec,
  FillSpec,
  TableBorderSpec,
  TableStyleSpec,
  TextAlign,
  TextStyleSpec,
  ThemeSpec,
} from "./spec.js";
import {
  assertAllowedKeys,
  assertArrayInput,
  assertObjectInput,
  assertObjectWithKeys,
  defineDataProperty,
  formatMapKey,
  isPlainRecord,
  keysOf,
  normalizeFiniteNumber,
  normalizeTableBorderSpec,
} from "./validate.js";

export type TextStyleInput = TextStyleSpec;

export interface TextStylePatch {
  readonly extends?: string;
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
  readonly extends?: string;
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

export type ChartThemeInput = ChartThemeSpec;

export interface ChartCompactThresholdsPatch {
  readonly narrowWidth?: number;
  readonly shortHeight?: number;
}

export interface ChartMinPlotSizePatch {
  readonly width?: number;
  readonly height?: number;
}

export interface ChartTypographyScalePatch {
  readonly tickSize?: number;
  readonly axisLabelSize?: number;
  readonly valueSize?: number;
  readonly legendSize?: number;
}

export interface ChartTypographyPatch {
  readonly regular?: ChartTypographyScalePatch;
  readonly compact?: ChartTypographyScalePatch;
}

export interface ChartLineWidthScalePatch {
  readonly primary?: number;
  readonly secondary?: number;
  readonly muted?: number;
}

export interface ChartLineWidthsPatch {
  readonly regular?: ChartLineWidthScalePatch;
  readonly compact?: ChartLineWidthScalePatch;
}

export interface ChartThemePatch {
  readonly fontRole?: string;
  readonly series?: readonly string[];
  readonly actualColor?: string;
  readonly forecastColor?: string;
  readonly positiveColor?: string;
  readonly negativeColor?: string;
  readonly mutedBarColor?: string;
  readonly axisColor?: string;
  readonly gridColor?: string;
  readonly labelColor?: string;
  readonly mutedLabelColor?: string;
  readonly forecastZoneFill?: string;
  readonly legendCardFill?: string;
  readonly legendCardBorder?: string;
  readonly calloutFill?: string;
  readonly referenceLineColor?: string;
  readonly markerHaloColor?: string;
  readonly compactThresholds?: ChartCompactThresholdsPatch;
  readonly minPlotSize?: ChartMinPlotSizePatch;
  readonly typography?: ChartTypographyPatch;
  readonly lineWidths?: ChartLineWidthsPatch | null;
}

export interface ThemeInput {
  readonly colors: Readonly<Record<string, string>>;
  readonly fonts: Readonly<Record<string, readonly string[]>>;
  readonly textStyles: Readonly<Record<string, TextStyleInput>>;
  readonly tableStyles?: Readonly<Record<string, TableStyleInput>>;
  readonly chart?: ChartThemeInput;
}

export interface ThemePatch {
  readonly colors?: Readonly<Record<string, string>>;
  readonly fonts?: Readonly<Record<string, readonly string[]>>;
  readonly textStyles?: Readonly<Record<string, TextStylePatch>>;
  readonly tableStyles?: Readonly<Record<string, TableStylePatch>>;
  readonly chart?: ChartThemePatch | null;
}

type CheckedDraft<Spec extends object, Draft extends object> = [keyof Spec] extends [keyof Draft]
  ? Draft
  : never;

type NullFieldPolicy = "clear" | "forbid";

const THEME_INPUT_KEYS = keysOf<ThemeInput>({
  colors: true,
  fonts: true,
  textStyles: true,
  tableStyles: true,
  chart: true,
});
const THEME_PATCH_KEYS = keysOf<ThemePatch>({
  colors: true,
  fonts: true,
  textStyles: true,
  tableStyles: true,
  chart: true,
});
const TEXT_STYLE_SPEC_KEYS = keysOf<TextStyleSpec>({
  fontRole: true,
  size: true,
  weight: true,
  italic: true,
  leading: true,
  letterSpacing: true,
  color: true,
  strongWeight: true,
  strongColor: true,
  linkColor: true,
  linkUnderline: true,
  tnum: true,
});
const TEXT_STYLE_PATCH_KEYS = keysOf<TextStylePatch>({
  extends: true,
  fontRole: true,
  size: true,
  weight: true,
  italic: true,
  leading: true,
  letterSpacing: true,
  color: true,
  strongWeight: true,
  strongColor: true,
  linkColor: true,
  linkUnderline: true,
  tnum: true,
});
const TABLE_STYLE_SPEC_KEYS = keysOf<TableStyleSpec>({
  cellPadding: true,
  headerPadding: true,
  valign: true,
  headerValign: true,
  sectionValign: true,
  subtotalValign: true,
  totalValign: true,
  textStyle: true,
  headerTextStyle: true,
  sectionTextStyle: true,
  subtotalTextStyle: true,
  totalTextStyle: true,
  baseFill: true,
  headerFill: true,
  stripeFill: true,
  sectionFill: true,
  subtotalFill: true,
  totalFill: true,
  topRule: true,
  bottomRule: true,
  headerRowRule: true,
  headerBottom: true,
  rowRule: true,
  sectionTop: true,
  sectionBottom: true,
  subtotalTop: true,
  subtotalBottom: true,
  totalTop: true,
  totalBottom: true,
  colRule: true,
});
const TABLE_STYLE_PATCH_KEYS = keysOf<TableStylePatch>({
  extends: true,
  cellPadding: true,
  headerPadding: true,
  valign: true,
  headerValign: true,
  sectionValign: true,
  subtotalValign: true,
  totalValign: true,
  textStyle: true,
  headerTextStyle: true,
  sectionTextStyle: true,
  subtotalTextStyle: true,
  totalTextStyle: true,
  baseFill: true,
  headerFill: true,
  stripeFill: true,
  sectionFill: true,
  subtotalFill: true,
  totalFill: true,
  topRule: true,
  bottomRule: true,
  headerRowRule: true,
  headerBottom: true,
  rowRule: true,
  sectionTop: true,
  sectionBottom: true,
  subtotalTop: true,
  subtotalBottom: true,
  totalTop: true,
  totalBottom: true,
  colRule: true,
});
const CHART_THEME_KEYS = keysOf<ChartThemeSpec>({
  fontRole: true,
  series: true,
  actualColor: true,
  forecastColor: true,
  positiveColor: true,
  negativeColor: true,
  mutedBarColor: true,
  axisColor: true,
  gridColor: true,
  labelColor: true,
  mutedLabelColor: true,
  forecastZoneFill: true,
  legendCardFill: true,
  legendCardBorder: true,
  calloutFill: true,
  referenceLineColor: true,
  markerHaloColor: true,
  compactThresholds: true,
  minPlotSize: true,
  typography: true,
  lineWidths: true,
});
const CHART_COMPACT_THRESHOLDS_KEYS = keysOf<ChartCompactThresholdsSpec>({
  narrowWidth: true,
  shortHeight: true,
});
const CHART_MIN_PLOT_SIZE_KEYS = keysOf<ChartMinPlotSizeSpec>({
  width: true,
  height: true,
});
const CHART_TYPOGRAPHY_KEYS = keysOf<ChartTypographySpec>({
  regular: true,
  compact: true,
});
const CHART_TYPOGRAPHY_SCALE_KEYS = keysOf<ChartTypographyScaleSpec>({
  tickSize: true,
  axisLabelSize: true,
  valueSize: true,
  legendSize: true,
});
const CHART_LINE_WIDTHS_KEYS = keysOf<ChartLineWidthsSpec>({
  regular: true,
  compact: true,
});
const CHART_LINE_WIDTH_SCALE_KEYS = keysOf<ChartLineWidthScaleSpec>({
  primary: true,
  secondary: true,
  muted: true,
});

const VALIGN_KEYS = [
  "valign",
  "headerValign",
  "sectionValign",
  "subtotalValign",
  "totalValign",
] as const;

const TEXT_STYLE_KEYS = [
  "headerTextStyle",
  "sectionTextStyle",
  "subtotalTextStyle",
  "totalTextStyle",
] as const;

const FILL_KEYS = [
  "baseFill",
  "headerFill",
  "stripeFill",
  "sectionFill",
  "subtotalFill",
  "totalFill",
] as const;

const BORDER_KEYS = [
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
] as const;

type MutableTheme = CheckedDraft<
  ThemeSpec,
  {
    colors: Record<string, string>;
    fonts: Record<string, string[]>;
    textStyles: Record<string, TextStyleSpec>;
    tableStyles: Record<string, TableStyleSpec>;
    chart?: ChartThemeSpec;
  }
>;

type MutableChartCompactThresholds = CheckedDraft<
  ChartCompactThresholdsSpec,
  {
    narrowWidth: number;
    shortHeight: number;
  }
>;

type MutableChartMinPlotSize = CheckedDraft<
  ChartMinPlotSizeSpec,
  {
    width: number;
    height: number;
  }
>;

type MutableChartTypographyScale = CheckedDraft<
  ChartTypographyScaleSpec,
  {
    tickSize: number;
    axisLabelSize: number;
    valueSize: number;
    legendSize: number;
  }
>;

type MutableChartTypography = CheckedDraft<
  ChartTypographySpec,
  {
    regular: ChartTypographyScaleSpec;
    compact: ChartTypographyScaleSpec;
  }
>;

type MutableChartLineWidthScale = CheckedDraft<
  ChartLineWidthScaleSpec,
  {
    primary: number;
    secondary: number;
    muted: number;
  }
>;

type MutableChartLineWidths = CheckedDraft<
  ChartLineWidthsSpec,
  {
    regular: ChartLineWidthScaleSpec;
    compact: ChartLineWidthScaleSpec;
  }
>;

type MutableChartTheme = CheckedDraft<
  ChartThemeSpec,
  {
    fontRole: string;
    series: string[];
    actualColor: string;
    forecastColor: string;
    positiveColor: string;
    negativeColor: string;
    mutedBarColor: string;
    axisColor: string;
    gridColor: string;
    labelColor: string;
    mutedLabelColor: string;
    forecastZoneFill: string;
    legendCardFill: string;
    legendCardBorder: string;
    calloutFill: string;
    referenceLineColor: string;
    markerHaloColor: string;
    compactThresholds: ChartCompactThresholdsSpec;
    minPlotSize: ChartMinPlotSizeSpec;
    typography: ChartTypographySpec;
    lineWidths?: ChartLineWidthsSpec;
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
  assertObjectWithKeys(
    patch,
    nullPolicy === "clear" ? TEXT_STYLE_PATCH_KEYS : TEXT_STYLE_SPEC_KEYS,
    "textStyle",
    astPath,
  );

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
  assertObjectWithKeys(
    patch,
    nullPolicy === "clear" ? TABLE_STYLE_PATCH_KEYS : TABLE_STYLE_SPEC_KEYS,
    "tableStyle",
    astPath,
  );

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

  for (const key of VALIGN_KEYS) {
    const merged = mergeOptionalValue(base?.[key], patch[key], nullPolicy, `${astPath}.${key}`);
    if (merged !== undefined) out[key] = merged;
  }

  for (const key of TEXT_STYLE_KEYS) {
    const merged = mergeOptionalValue(base?.[key], patch[key], nullPolicy, `${astPath}.${key}`);
    if (merged !== undefined) out[key] = merged;
  }

  for (const key of FILL_KEYS) {
    const merged = mergeOptionalFill(base?.[key], patch[key], nullPolicy, `${astPath}.${key}`);
    if (merged !== undefined) out[key] = merged;
  }

  for (const key of BORDER_KEYS) {
    const merged = mergeOptionalBorder(base?.[key], patch[key], nullPolicy, `${astPath}.${key}`);
    if (merged !== undefined) out[key] = merged;
  }

  return out;
}

function assertOptionalPatchRecord<T extends object>(
  value: T | undefined,
  fieldName: string,
  parentPath: string,
): T | undefined {
  const raw: unknown = value;
  if (raw === undefined) {
    return undefined;
  }
  const fieldPath = `${parentPath}.${fieldName}`;
  if (raw === null) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${fieldPath}\`: required field \`${fieldName}\` cannot be null`,
      { astPath: fieldPath },
    );
  }
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${fieldPath}\`: expected object`, {
      astPath: fieldPath,
    });
  }
  return value;
}

interface ResolvedTypographyScaleDraft {
  readonly tickSize: number | undefined;
  readonly axisLabelSize: number | undefined;
  readonly valueSize: number | undefined;
  readonly legendSize: number | undefined;
}

function resolveTypographyScaleDraft(
  base: ChartTypographyScaleSpec | undefined,
  patch: ChartTypographyScalePatch | undefined,
  scalePath: string,
): ResolvedTypographyScaleDraft {
  return {
    tickSize: resolveRequiredField(base?.tickSize, patch?.tickSize, "tickSize", scalePath),
    axisLabelSize: resolveRequiredField(
      base?.axisLabelSize,
      patch?.axisLabelSize,
      "axisLabelSize",
      scalePath,
    ),
    valueSize: resolveRequiredField(base?.valueSize, patch?.valueSize, "valueSize", scalePath),
    legendSize: resolveRequiredField(base?.legendSize, patch?.legendSize, "legendSize", scalePath),
  };
}

function collectMissingTypographyScaleFields(
  patch: ChartTypographyScalePatch | undefined,
  draft: ResolvedTypographyScaleDraft,
  prefix: string,
  missing: string[],
): void {
  if (patch === undefined) {
    missing.push(prefix);
    return;
  }
  if (draft.tickSize === undefined) missing.push(`${prefix}.tickSize`);
  if (draft.axisLabelSize === undefined) missing.push(`${prefix}.axisLabelSize`);
  if (draft.valueSize === undefined) missing.push(`${prefix}.valueSize`);
  if (draft.legendSize === undefined) missing.push(`${prefix}.legendSize`);
}

function finalizeTypographyScale(
  draft: ResolvedTypographyScaleDraft,
  scalePath: string,
  chartPath: string,
): MutableChartTypographyScale {
  if (
    draft.tickSize === undefined ||
    draft.axisLabelSize === undefined ||
    draft.valueSize === undefined ||
    draft.legendSize === undefined
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `chart theme at \`${chartPath}\` is missing required typography fields`,
      { astPath: chartPath },
    );
  }
  return {
    tickSize: normalizeFiniteNumber(draft.tickSize, `${scalePath}.tickSize`),
    axisLabelSize: normalizeFiniteNumber(draft.axisLabelSize, `${scalePath}.axisLabelSize`),
    valueSize: normalizeFiniteNumber(draft.valueSize, `${scalePath}.valueSize`),
    legendSize: normalizeFiniteNumber(draft.legendSize, `${scalePath}.legendSize`),
  };
}

interface ResolvedLineWidthScaleDraft {
  readonly primary: number | undefined;
  readonly secondary: number | undefined;
  readonly muted: number | undefined;
}

function resolveLineWidthScaleDraft(
  base: ChartLineWidthScaleSpec | undefined,
  patch: ChartLineWidthScalePatch | undefined,
  scalePath: string,
): ResolvedLineWidthScaleDraft {
  return {
    primary: resolveRequiredField(base?.primary, patch?.primary, "primary", scalePath),
    secondary: resolveRequiredField(base?.secondary, patch?.secondary, "secondary", scalePath),
    muted: resolveRequiredField(base?.muted, patch?.muted, "muted", scalePath),
  };
}

function collectMissingLineWidthScaleFields(
  patch: ChartLineWidthScalePatch | undefined,
  draft: ResolvedLineWidthScaleDraft,
  prefix: string,
  missing: string[],
): void {
  if (patch === undefined) {
    missing.push(prefix);
    return;
  }
  if (draft.primary === undefined) missing.push(`${prefix}.primary`);
  if (draft.secondary === undefined) missing.push(`${prefix}.secondary`);
  if (draft.muted === undefined) missing.push(`${prefix}.muted`);
}

function finalizeLineWidthScale(
  draft: ResolvedLineWidthScaleDraft,
  scalePath: string,
  lineWidthsPath: string,
): MutableChartLineWidthScale {
  if (draft.primary === undefined || draft.secondary === undefined || draft.muted === undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      `chart lineWidths at \`${lineWidthsPath}\` is missing required fields`,
      { astPath: lineWidthsPath },
    );
  }
  return {
    primary: normalizeFiniteNumber(draft.primary, `${scalePath}.primary`),
    secondary: normalizeFiniteNumber(draft.secondary, `${scalePath}.secondary`),
    muted: normalizeFiniteNumber(draft.muted, `${scalePath}.muted`),
  };
}

function buildChartTheme(
  base: ChartThemeSpec | undefined,
  patch: ChartThemePatch,
  astPath: string,
  nullPolicy: NullFieldPolicy,
): ChartThemeSpec {
  assertObjectWithKeys(patch, CHART_THEME_KEYS, "chart theme", astPath);

  const fontRole = resolveRequiredField(base?.fontRole, patch.fontRole, "fontRole", astPath);
  const series = resolveRequiredField(base?.series, patch.series, "series", astPath);
  const rawSeries: unknown = series;
  if (rawSeries !== undefined && !Array.isArray(rawSeries)) {
    const seriesPath = `${astPath}.series`;
    throw new F10Error("INVALID_VALUE", `invalid value at \`${seriesPath}\`: expected array`, {
      astPath: seriesPath,
    });
  }

  const actualColor = resolveRequiredField(
    base?.actualColor,
    patch.actualColor,
    "actualColor",
    astPath,
  );
  const forecastColor = resolveRequiredField(
    base?.forecastColor,
    patch.forecastColor,
    "forecastColor",
    astPath,
  );
  const positiveColor = resolveRequiredField(
    base?.positiveColor,
    patch.positiveColor,
    "positiveColor",
    astPath,
  );
  const negativeColor = resolveRequiredField(
    base?.negativeColor,
    patch.negativeColor,
    "negativeColor",
    astPath,
  );
  const mutedBarColor = resolveRequiredField(
    base?.mutedBarColor,
    patch.mutedBarColor,
    "mutedBarColor",
    astPath,
  );
  const axisColor = resolveRequiredField(base?.axisColor, patch.axisColor, "axisColor", astPath);
  const gridColor = resolveRequiredField(base?.gridColor, patch.gridColor, "gridColor", astPath);
  const labelColor = resolveRequiredField(
    base?.labelColor,
    patch.labelColor,
    "labelColor",
    astPath,
  );
  const mutedLabelColor = resolveRequiredField(
    base?.mutedLabelColor,
    patch.mutedLabelColor,
    "mutedLabelColor",
    astPath,
  );
  const forecastZoneFill = resolveRequiredField(
    base?.forecastZoneFill,
    patch.forecastZoneFill,
    "forecastZoneFill",
    astPath,
  );
  const legendCardFill = resolveRequiredField(
    base?.legendCardFill,
    patch.legendCardFill,
    "legendCardFill",
    astPath,
  );
  const legendCardBorder = resolveRequiredField(
    base?.legendCardBorder,
    patch.legendCardBorder,
    "legendCardBorder",
    astPath,
  );
  const calloutFill = resolveRequiredField(
    base?.calloutFill,
    patch.calloutFill,
    "calloutFill",
    astPath,
  );
  const referenceLineColor = resolveRequiredField(
    base?.referenceLineColor,
    patch.referenceLineColor,
    "referenceLineColor",
    astPath,
  );
  const markerHaloColor = resolveRequiredField(
    base?.markerHaloColor,
    patch.markerHaloColor,
    "markerHaloColor",
    astPath,
  );

  const compactPatch = assertOptionalPatchRecord(
    patch.compactThresholds,
    "compactThresholds",
    astPath,
  );
  const compactPath = `${astPath}.compactThresholds`;
  if (compactPatch !== undefined) {
    assertAllowedKeys(
      compactPatch,
      CHART_COMPACT_THRESHOLDS_KEYS,
      "compactThresholds",
      compactPath,
    );
  }
  const narrowWidth = resolveRequiredField(
    base?.compactThresholds.narrowWidth,
    compactPatch?.narrowWidth,
    "narrowWidth",
    compactPath,
  );
  const shortHeight = resolveRequiredField(
    base?.compactThresholds.shortHeight,
    compactPatch?.shortHeight,
    "shortHeight",
    compactPath,
  );

  const minPlotPatch = assertOptionalPatchRecord(patch.minPlotSize, "minPlotSize", astPath);
  const minPlotPath = `${astPath}.minPlotSize`;
  if (minPlotPatch !== undefined) {
    assertAllowedKeys(minPlotPatch, CHART_MIN_PLOT_SIZE_KEYS, "minPlotSize", minPlotPath);
  }
  const minPlotWidth = resolveRequiredField(
    base?.minPlotSize.width,
    minPlotPatch?.width,
    "width",
    minPlotPath,
  );
  const minPlotHeight = resolveRequiredField(
    base?.minPlotSize.height,
    minPlotPatch?.height,
    "height",
    minPlotPath,
  );

  const typographyPatch = assertOptionalPatchRecord(patch.typography, "typography", astPath);
  const typographyPath = `${astPath}.typography`;
  if (typographyPatch !== undefined) {
    assertAllowedKeys(typographyPatch, CHART_TYPOGRAPHY_KEYS, "typography", typographyPath);
  }
  const regularPatch = assertOptionalPatchRecord(
    typographyPatch?.regular,
    "regular",
    typographyPath,
  );
  const compactScalePatch = assertOptionalPatchRecord(
    typographyPatch?.compact,
    "compact",
    typographyPath,
  );
  const regularPath = `${typographyPath}.regular`;
  const compactScalePath = `${typographyPath}.compact`;
  if (regularPatch !== undefined) {
    assertAllowedKeys(regularPatch, CHART_TYPOGRAPHY_SCALE_KEYS, "typography.regular", regularPath);
  }
  if (compactScalePatch !== undefined) {
    assertAllowedKeys(
      compactScalePatch,
      CHART_TYPOGRAPHY_SCALE_KEYS,
      "typography.compact",
      compactScalePath,
    );
  }
  const regularDraft = resolveTypographyScaleDraft(
    base?.typography.regular,
    regularPatch,
    regularPath,
  );
  const compactScaleDraft = resolveTypographyScaleDraft(
    base?.typography.compact,
    compactScalePatch,
    compactScalePath,
  );

  const lineWidthsPath = `${astPath}.lineWidths`;
  const rawLineWidths: unknown = patch.lineWidths;
  let lineWidthsPatch: ChartLineWidthsPatch | null | undefined;
  if (rawLineWidths === undefined) {
    lineWidthsPatch = undefined;
  } else if (rawLineWidths === null) {
    if (nullPolicy === "forbid") {
      rejectForbiddenNull(lineWidthsPath);
    }
    lineWidthsPatch = null;
  } else {
    assertObjectWithKeys(rawLineWidths, CHART_LINE_WIDTHS_KEYS, "lineWidths", lineWidthsPath);
    lineWidthsPatch = patch.lineWidths;
  }

  const lineWidthsRegularPath = `${lineWidthsPath}.regular`;
  const lineWidthsCompactPath = `${lineWidthsPath}.compact`;
  let lineWidthsRegularPatch: ChartLineWidthScalePatch | undefined;
  let lineWidthsCompactPatch: ChartLineWidthScalePatch | undefined;
  let lineWidthsRegularDraft: ResolvedLineWidthScaleDraft | undefined;
  let lineWidthsCompactDraft: ResolvedLineWidthScaleDraft | undefined;

  if (
    lineWidthsPatch !== null &&
    (lineWidthsPatch !== undefined || base?.lineWidths !== undefined)
  ) {
    lineWidthsRegularPatch = assertOptionalPatchRecord(
      lineWidthsPatch?.regular,
      "regular",
      lineWidthsPath,
    );
    lineWidthsCompactPatch = assertOptionalPatchRecord(
      lineWidthsPatch?.compact,
      "compact",
      lineWidthsPath,
    );
    if (lineWidthsRegularPatch !== undefined) {
      assertAllowedKeys(
        lineWidthsRegularPatch,
        CHART_LINE_WIDTH_SCALE_KEYS,
        "lineWidths.regular",
        lineWidthsRegularPath,
      );
    }
    if (lineWidthsCompactPatch !== undefined) {
      assertAllowedKeys(
        lineWidthsCompactPatch,
        CHART_LINE_WIDTH_SCALE_KEYS,
        "lineWidths.compact",
        lineWidthsCompactPath,
      );
    }
    lineWidthsRegularDraft = resolveLineWidthScaleDraft(
      base?.lineWidths?.regular,
      lineWidthsRegularPatch,
      lineWidthsRegularPath,
    );
    lineWidthsCompactDraft = resolveLineWidthScaleDraft(
      base?.lineWidths?.compact,
      lineWidthsCompactPatch,
      lineWidthsCompactPath,
    );
  }

  if (base === undefined) {
    const missing: string[] = [];
    if (fontRole === undefined) missing.push("fontRole");
    if (series === undefined) missing.push("series");
    if (actualColor === undefined) missing.push("actualColor");
    if (forecastColor === undefined) missing.push("forecastColor");
    if (positiveColor === undefined) missing.push("positiveColor");
    if (negativeColor === undefined) missing.push("negativeColor");
    if (mutedBarColor === undefined) missing.push("mutedBarColor");
    if (axisColor === undefined) missing.push("axisColor");
    if (gridColor === undefined) missing.push("gridColor");
    if (labelColor === undefined) missing.push("labelColor");
    if (mutedLabelColor === undefined) missing.push("mutedLabelColor");
    if (forecastZoneFill === undefined) missing.push("forecastZoneFill");
    if (legendCardFill === undefined) missing.push("legendCardFill");
    if (legendCardBorder === undefined) missing.push("legendCardBorder");
    if (calloutFill === undefined) missing.push("calloutFill");
    if (referenceLineColor === undefined) missing.push("referenceLineColor");
    if (markerHaloColor === undefined) missing.push("markerHaloColor");

    if (compactPatch === undefined) {
      missing.push("compactThresholds");
    } else {
      if (narrowWidth === undefined) missing.push("compactThresholds.narrowWidth");
      if (shortHeight === undefined) missing.push("compactThresholds.shortHeight");
    }

    if (minPlotPatch === undefined) {
      missing.push("minPlotSize");
    } else {
      if (minPlotWidth === undefined) missing.push("minPlotSize.width");
      if (minPlotHeight === undefined) missing.push("minPlotSize.height");
    }

    if (typographyPatch === undefined) {
      missing.push("typography");
    } else {
      collectMissingTypographyScaleFields(
        regularPatch,
        regularDraft,
        "typography.regular",
        missing,
      );
      collectMissingTypographyScaleFields(
        compactScalePatch,
        compactScaleDraft,
        "typography.compact",
        missing,
      );
    }

    if (missing.length > 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `chart theme at \`${astPath}\` is missing required field(s): ${missing.join(", ")}`,
        { astPath },
      );
    }
  }

  if (
    fontRole === undefined ||
    series === undefined ||
    actualColor === undefined ||
    forecastColor === undefined ||
    positiveColor === undefined ||
    negativeColor === undefined ||
    mutedBarColor === undefined ||
    axisColor === undefined ||
    gridColor === undefined ||
    labelColor === undefined ||
    mutedLabelColor === undefined ||
    forecastZoneFill === undefined ||
    legendCardFill === undefined ||
    legendCardBorder === undefined ||
    calloutFill === undefined ||
    referenceLineColor === undefined ||
    markerHaloColor === undefined ||
    narrowWidth === undefined ||
    shortHeight === undefined ||
    minPlotWidth === undefined ||
    minPlotHeight === undefined
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `chart theme at \`${astPath}\` is missing required fields`,
      {
        astPath,
      },
    );
  }

  const compactThresholds: MutableChartCompactThresholds = {
    narrowWidth: normalizeFiniteNumber(narrowWidth, `${compactPath}.narrowWidth`),
    shortHeight: normalizeFiniteNumber(shortHeight, `${compactPath}.shortHeight`),
  };

  const minPlotSize: MutableChartMinPlotSize = {
    width: normalizeFiniteNumber(minPlotWidth, `${minPlotPath}.width`),
    height: normalizeFiniteNumber(minPlotHeight, `${minPlotPath}.height`),
  };

  const typography: MutableChartTypography = {
    regular: finalizeTypographyScale(regularDraft, regularPath, astPath),
    compact: finalizeTypographyScale(compactScaleDraft, compactScalePath, astPath),
  };

  const out: MutableChartTheme = {
    fontRole,
    series: [...series],
    actualColor,
    forecastColor,
    positiveColor,
    negativeColor,
    mutedBarColor,
    axisColor,
    gridColor,
    labelColor,
    mutedLabelColor,
    forecastZoneFill,
    legendCardFill,
    legendCardBorder,
    calloutFill,
    referenceLineColor,
    markerHaloColor,
    compactThresholds,
    minPlotSize,
    typography,
  };

  if (
    lineWidthsPatch !== null &&
    lineWidthsRegularDraft !== undefined &&
    lineWidthsCompactDraft !== undefined
  ) {
    if (base?.lineWidths === undefined) {
      const missingLineWidths: string[] = [];
      collectMissingLineWidthScaleFields(
        lineWidthsRegularPatch,
        lineWidthsRegularDraft,
        "regular",
        missingLineWidths,
      );
      collectMissingLineWidthScaleFields(
        lineWidthsCompactPatch,
        lineWidthsCompactDraft,
        "compact",
        missingLineWidths,
      );
      if (missingLineWidths.length > 0) {
        throw new F10Error(
          "INVALID_VALUE",
          `chart lineWidths at \`${lineWidthsPath}\` is missing required field(s): ${missingLineWidths.join(", ")}`,
          { astPath: lineWidthsPath },
        );
      }
    }
    const lineWidths: MutableChartLineWidths = {
      regular: finalizeLineWidthScale(
        lineWidthsRegularDraft,
        lineWidthsRegularPath,
        lineWidthsPath,
      ),
      compact: finalizeLineWidthScale(
        lineWidthsCompactDraft,
        lineWidthsCompactPath,
        lineWidthsPath,
      ),
    };
    out.lineWidths = lineWidths;
  }

  return out;
}

function buildMutableTheme(input: ThemeInput): MutableTheme {
  assertObjectWithKeys(input, THEME_INPUT_KEYS, "theme", "");
  assertObjectInput(input.colors, "colors");
  assertObjectInput(input.fonts, "fonts");
  assertObjectInput(input.textStyles, "textStyles");
  if (input.tableStyles !== undefined) {
    assertObjectInput(input.tableStyles, "tableStyles");
  }

  const colors: Record<string, string> = {};
  for (const [key, value] of Object.entries(input.colors)) {
    if (value === undefined) continue;
    defineDataProperty(colors, key, value);
  }

  const fonts: Record<string, string[]> = {};
  for (const [role, stack] of Object.entries(input.fonts)) {
    if (stack === undefined) continue;
    assertArrayInput(stack, formatMapKey("fonts", role));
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

  const out: MutableTheme = { colors, fonts, textStyles, tableStyles };

  const rawChart: unknown = input.chart;
  if (rawChart === null) {
    rejectForbiddenNull("chart");
  }
  if (input.chart !== undefined) {
    out.chart = buildChartTheme(undefined, input.chart, "chart", "forbid");
  }

  return out;
}

/**
 * Builds a canonical `ThemeSpec`, lowering `EdgesInput` and `FillInput` shorthands on `tableStyles`.
 */
export function theme(input: ThemeInput): ThemeSpec {
  return buildMutableTheme(input);
}

function applyStylePatches<TSpec extends object, TPatch extends { readonly extends?: string }>(
  nextMap: Record<string, TSpec>,
  patchMap: Readonly<Record<string, TPatch>>,
  mapName: "textStyles" | "tableStyles",
  kindLabel: "textStyle" | "tableStyle",
  unknownCode: "UNKNOWN_TEXT_STYLE" | "UNKNOWN_TABLE_STYLE",
  allowedPatchKeys: ReadonlySet<string>,
  buildStyle: (
    base: TSpec | undefined,
    patch: TPatch,
    styleKey: string,
    astPath: string,
    nullPolicy: NullFieldPolicy,
  ) => TSpec,
): void {
  const patchKeys = Object.keys(patchMap);
  const patchEntries = new Map<string, TPatch>();
  for (const key of patchKeys) {
    const entry = patchMap[key];
    if (entry === undefined) continue;
    patchEntries.set(key, entry);
  }

  const visiting = new Set<string>();
  const resolved = new Map<string, TSpec>();

  const resolve = (key: string): TSpec => {
    const cached = resolved.get(key);
    if (cached !== undefined) {
      return cached;
    }

    const stylePatch = patchEntries.get(key);
    const astPath = formatMapKey(mapName, key);
    if (stylePatch === undefined) {
      throw new F10Error(unknownCode, `unknown ${kindLabel} \`${key}\` at \`${astPath}\``, {
        astPath,
      });
    }
    assertObjectWithKeys(stylePatch, allowedPatchKeys, kindLabel, astPath);

    const rawExtends: unknown = Object.hasOwn(stylePatch, "extends")
      ? Reflect.get(stylePatch, "extends")
      : undefined;

    let baseStyle: TSpec | undefined;
    if (rawExtends !== undefined) {
      const extendsPath = `${astPath}.extends`;
      if (typeof rawExtends !== "string" || rawExtends.trim().length === 0) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid value at \`${extendsPath}\`: expected non-empty string`,
          { astPath: extendsPath },
        );
      }

      if (rawExtends === key || visiting.has(rawExtends)) {
        throw new F10Error(
          "INVALID_VALUE",
          `cyclic ${kindLabel} inheritance at \`${extendsPath}\`: \`${key}\` cannot extend \`${rawExtends}\``,
          { astPath: extendsPath },
        );
      }

      visiting.add(key);
      try {
        if (patchEntries.has(rawExtends)) {
          baseStyle = resolve(rawExtends);
        } else if (Object.hasOwn(nextMap, rawExtends)) {
          baseStyle = nextMap[rawExtends];
        } else {
          throw new F10Error(
            unknownCode,
            `unknown ${kindLabel} \`${rawExtends}\` at \`${extendsPath}\``,
            { astPath: extendsPath },
          );
        }
      } finally {
        visiting.delete(key);
      }
    } else {
      baseStyle = Object.hasOwn(nextMap, key) ? nextMap[key] : undefined;
    }

    const built = buildStyle(baseStyle, stylePatch, key, astPath, "clear");
    resolved.set(key, built);
    return built;
  };

  for (const key of patchEntries.keys()) {
    resolve(key);
  }

  for (const key of patchEntries.keys()) {
    const built = resolved.get(key);
    if (built !== undefined) {
      defineDataProperty(nextMap, key, built);
    }
  }
}

/**
 * Immutably derives a new `ThemeSpec` by merging `patch` onto `base`.
 *
 * Existing `textStyles` / `tableStyles` entries merge shallowly and strip optional properties
 * patched to `null`; entries specifying `extends` clone and rebase onto the named post-patch
 * style (stripping `extends` from the canonical output); newly added entries without `extends`
 * must provide all required fields. `chart` deep-merges onto an existing `base.chart`, clears
 * when patched to `null`, or requires all fields when adding `chart` to a chartless base.
 */
export function extendTheme(base: ThemeSpec, patch: ThemePatch): ThemeSpec {
  const next = buildMutableTheme(base);
  assertObjectWithKeys(patch, THEME_PATCH_KEYS, "theme patch", "");

  if (patch.colors !== undefined) {
    assertObjectInput(patch.colors, "colors");
    for (const [key, value] of Object.entries(patch.colors)) {
      if (value === undefined) continue;
      defineDataProperty(next.colors, key, value);
    }
  }

  if (patch.fonts !== undefined) {
    assertObjectInput(patch.fonts, "fonts");
    for (const [role, stack] of Object.entries(patch.fonts)) {
      if (stack === undefined) continue;
      assertArrayInput(stack, formatMapKey("fonts", role));
      defineDataProperty(next.fonts, role, [...stack]);
    }
  }

  if (patch.textStyles !== undefined) {
    assertObjectInput(patch.textStyles, "textStyles");
    applyStylePatches(
      next.textStyles,
      patch.textStyles,
      "textStyles",
      "textStyle",
      "UNKNOWN_TEXT_STYLE",
      TEXT_STYLE_PATCH_KEYS,
      buildTextStyle,
    );
  }

  if (patch.tableStyles !== undefined) {
    assertObjectInput(patch.tableStyles, "tableStyles");
    applyStylePatches(
      next.tableStyles,
      patch.tableStyles,
      "tableStyles",
      "tableStyle",
      "UNKNOWN_TABLE_STYLE",
      TABLE_STYLE_PATCH_KEYS,
      buildTableStyle,
    );
  }

  if (patch.chart === null) {
    delete next.chart;
  } else if (patch.chart !== undefined) {
    next.chart = buildChartTheme(next.chart, patch.chart, "chart", "clear");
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
  assertObjectInput(fallbacks, "");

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
    assertArrayInput(extras, formatMapKey("fonts", role));
    for (const family of extras) {
      if (!stack.includes(family)) {
        stack.push(family);
      }
    }
  }

  return next;
}
