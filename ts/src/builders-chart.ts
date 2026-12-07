import type { BoxWrapperOptions, Maybe } from "./builders.js";
import {
  compactMaybe,
  hasBoxWrapperOption,
  isReadonlyArray,
  normalizeMaybeValue,
  stack,
  wrapInBox,
} from "./builders.js";
import { F10Error } from "./errors.js";
import type { AxisLimitsInput } from "./shorthands.js";
import { normalizeAxisLimitsInput } from "./shorthands.js";
import type {
  BandMarkSpec,
  BandSpanSpec,
  BarSeriesSpec,
  BoxSpec,
  CalloutMarkSpec,
  ChartLegendLoc,
  ChartMarkSpec,
  ChartMarkerShape,
  ChartNodeSpec,
  ChartSpec,
  EndLabelMode,
  FlexItemSpec,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GroupedBarsSpec,
  GroupedHorizontalBarsSpec,
  GrowthArrowMarkSpec,
  HorizontalBarsSpec,
  LineOverlayMarkSpec,
  LineSeriesSpec,
  MarkLabelPlacement,
  MultiScenarioLinesSpec,
  NodeSpec,
  PointMarkerMarkSpec,
  PrimaryLineOverlayAxisSpec,
  ReferenceLineMarkSpec,
  SeriesMarker,
  SlotSizeSpec,
  StackedTimelineBarsSpec,
  StackSpec,
  StrokeStyle,
  TimelineBarsSpec,
  ValueDomainMode,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
} from "./spec.js";
import {
  normalizeBandSpan,
  normalizeBarSeries,
  normalizeChartSpec,
  normalizeFootballFieldFields,
  normalizeFootballFieldRange,
  normalizeGroupedBarsFields,
  normalizeGroupedHorizontalBarsFields,
  normalizeHorizontalBarsFields,
  normalizeLineOverlayFields,
  normalizeLineSeries,
  normalizeMultiScenarioLinesFields,
  normalizeStackedTimelineBarsFields,
  normalizeTimelineBarsFields,
  normalizeVarianceBridgeFields,
  normalizeVarianceBridgeStep,
} from "./validate-chart.js";
import {
  assertObjectInput,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  normalizeSlotSize,
  withObjectCycleGuard,
} from "./validate.js";

export type ChartBoxOptions = BoxWrapperOptions;
export type ExhibitBoxOptions = BoxWrapperOptions;

export type ChartLeafOptions = { readonly label?: string } & {
  readonly [K in keyof ChartBoxOptions]?: never;
};

export type ChartOptions = { readonly label?: string } & ChartBoxOptions;

export interface ReferenceLineOptions {
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
}

export interface BandOptions {
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
  readonly opacity?: number;
  readonly edgeStyle?: StrokeStyle;
}

export interface PointMarkerOptions {
  readonly categoryIndex: number;
  readonly value: number;
  readonly shape?: ChartMarkerShape;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
}

export interface CalloutOptions {
  readonly categoryIndex: number;
  readonly value: number;
  readonly text: string;
  readonly color?: string;
}

export interface GrowthArrowOptions {
  readonly startIndex: number;
  readonly endIndex: number;
  readonly startSeriesIndex?: number;
  readonly endSeriesIndex?: number;
  readonly startValue: number;
  readonly endValue: number;
  readonly label: string;
  readonly color?: string;
}

export interface SecondaryLineOverlayAxisInput {
  readonly type: "secondary";
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly domainMode?: ValueDomainMode;
}

export type LineOverlayAxisInput = PrimaryLineOverlayAxisSpec | SecondaryLineOverlayAxisInput;

export interface LineOverlayOptions {
  readonly values: readonly (number | null)[];
  readonly axis: LineOverlayAxisInput;
  readonly label?: string;
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
  readonly showValues?: boolean;
}

export interface BarSeriesOptions {
  readonly color?: string;
}

export interface LineSeriesOptions {
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
}

export interface TimelineBarsOptions {
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly forecastStart?: number;
  readonly actualColor?: string;
  readonly forecastColor?: string;
  readonly actualLabel?: string;
  readonly forecastLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface StackedTimelineBarsOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showTotals?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface GroupedBarsOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface MultiScenarioLinesOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<LineSeriesSpec>[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly domainMode?: ValueDomainMode;
  readonly endLabels?: EndLabelMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface VarianceBridgeOptions {
  readonly steps: readonly Maybe<VarianceBridgeStepSpec>[];
  readonly totalColor?: string;
  readonly positiveColor?: string;
  readonly negativeColor?: string;
  readonly totalLabel?: string;
  readonly positiveLabel?: string;
  readonly negativeLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface HorizontalBarsOptions {
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly highlightIndex?: number;
  readonly barColor?: string;
  readonly highlightColor?: string;
  readonly barLabel?: string;
  readonly highlightLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface GroupedHorizontalBarsOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface FootballFieldRangeOptions {
  readonly midpoint?: number;
  readonly color?: string;
}

export interface FootballFieldOptions {
  readonly ranges: readonly Maybe<FootballFieldRangeSpec>[];
  readonly barColor?: string;
  readonly midpointColor?: string;
  readonly rangeLabel?: string;
  readonly midpointLabel?: string;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly domainMode?: ValueDomainMode;
  readonly showValues?: boolean;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface ExhibitStackBaseOptions {
  readonly title?: Maybe<NodeSpec>;
  readonly subtitle?: Maybe<NodeSpec>;
  readonly body: NodeSpec;
  readonly source?: Maybe<NodeSpec>;
  readonly gap?: number;
  readonly headerGap?: number;
  readonly bodySize?: SlotSizeSpec;
  readonly label?: string;
}

export type ExhibitStackOptions = ExhibitStackBaseOptions & {
  readonly [K in keyof ExhibitBoxOptions]?: never;
};

export type ExhibitOptions = ExhibitStackBaseOptions & ExhibitBoxOptions;

// ---------------------------------------------------------------------------
// Chart & Exhibit builders
// ---------------------------------------------------------------------------

export function referenceLine(
  value: number,
  options?: ReferenceLineOptions,
): ReferenceLineMarkSpec {
  const out: {
    type: "referenceLine";
    value: number;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
    lineStyle?: StrokeStyle;
  } = {
    type: "referenceLine",
    value: normalizeFiniteF64(value, "value"),
  };
  if (options?.label !== undefined) out.label = options.label;
  if (options?.labelPlacement !== undefined) out.labelPlacement = options.labelPlacement;
  if (options?.color !== undefined) out.color = options.color;
  if (options?.lineStyle !== undefined) out.lineStyle = options.lineStyle;
  return out;
}

function buildBand(bandSpan: BandSpanSpec, options?: BandOptions): BandMarkSpec {
  const out: {
    type: "band";
    span: BandSpanSpec;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
    opacity?: number;
    edgeStyle?: StrokeStyle;
  } = {
    type: "band",
    span: normalizeBandSpan(bandSpan, "span"),
  };
  if (options?.label !== undefined) out.label = options.label;
  if (options?.labelPlacement !== undefined) out.labelPlacement = options.labelPlacement;
  if (options?.color !== undefined) out.color = options.color;
  if (options?.opacity !== undefined) {
    out.opacity = normalizeFiniteNumber(options.opacity, "opacity");
  }
  if (options?.edgeStyle !== undefined) out.edgeStyle = options.edgeStyle;
  return out;
}

export function valueBand(start: number, end: number, options?: BandOptions): BandMarkSpec {
  return buildBand({ type: "value", start, end }, options);
}

export function categoryBand(
  startIndex: number,
  endIndex: number,
  options?: BandOptions,
): BandMarkSpec {
  return buildBand({ type: "category", startIndex, endIndex }, options);
}

export function pointMarker(options: PointMarkerOptions): PointMarkerMarkSpec {
  assertObjectInput(options, "");
  const out: {
    type: "pointMarker";
    categoryIndex: number;
    value: number;
    shape?: ChartMarkerShape;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
  } = {
    type: "pointMarker",
    categoryIndex: normalizeFiniteNumber(options.categoryIndex, "categoryIndex"),
    value: normalizeFiniteF64(options.value, "value"),
  };
  if (options.shape !== undefined) out.shape = options.shape;
  if (options.label !== undefined) out.label = options.label;
  if (options.labelPlacement !== undefined) out.labelPlacement = options.labelPlacement;
  if (options.color !== undefined) out.color = options.color;
  return out;
}

export function callout(options: CalloutOptions): CalloutMarkSpec {
  assertObjectInput(options, "");
  const out: {
    type: "callout";
    categoryIndex: number;
    value: number;
    text: string;
    color?: string;
  } = {
    type: "callout",
    categoryIndex: normalizeFiniteNumber(options.categoryIndex, "categoryIndex"),
    value: normalizeFiniteF64(options.value, "value"),
    text: options.text,
  };
  if (options.color !== undefined) out.color = options.color;
  return out;
}

export function growthArrow(options: GrowthArrowOptions): GrowthArrowMarkSpec {
  assertObjectInput(options, "");
  const out: {
    type: "growthArrow";
    startIndex: number;
    endIndex: number;
    startSeriesIndex?: number;
    endSeriesIndex?: number;
    startValue: number;
    endValue: number;
    label: string;
    color?: string;
  } = {
    type: "growthArrow",
    startIndex: normalizeFiniteNumber(options.startIndex, "startIndex"),
    endIndex: normalizeFiniteNumber(options.endIndex, "endIndex"),
    startValue: normalizeFiniteF64(options.startValue, "startValue"),
    endValue: normalizeFiniteF64(options.endValue, "endValue"),
    label: options.label,
  };
  if (options.startSeriesIndex !== undefined) {
    out.startSeriesIndex = normalizeFiniteNumber(options.startSeriesIndex, "startSeriesIndex");
  }
  if (options.endSeriesIndex !== undefined) {
    out.endSeriesIndex = normalizeFiniteNumber(options.endSeriesIndex, "endSeriesIndex");
  }
  if (options.color !== undefined) out.color = options.color;
  return out;
}

export function lineOverlay(options: LineOverlayOptions): LineOverlayMarkSpec {
  return normalizeLineOverlayFields(options, "", new Set(), normalizeAxisLimitsInput);
}

export function bridgeTotal(label: string, value: number): VarianceBridgeStepSpec {
  return normalizeVarianceBridgeStep({ label, kind: "total", value }, "");
}

export function bridgeDelta(label: string, value: number): VarianceBridgeStepSpec {
  return normalizeVarianceBridgeStep({ label, kind: "delta", value }, "");
}

export function footballFieldRange(
  label: string,
  low: number,
  high: number,
  options?: FootballFieldRangeOptions,
): FootballFieldRangeSpec {
  return normalizeFootballFieldRange(
    {
      label,
      low,
      high,
      ...(options?.midpoint !== undefined ? { midpoint: options.midpoint } : {}),
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function barSeries(
  name: string,
  values: readonly number[],
  options?: BarSeriesOptions,
): BarSeriesSpec {
  return normalizeBarSeries(
    {
      name,
      values,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function lineSeries(
  name: string,
  values: readonly (number | null)[],
  options?: LineSeriesOptions,
): LineSeriesSpec {
  return normalizeLineSeries(
    {
      name,
      values,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.lineStyle !== undefined ? { lineStyle: options.lineStyle } : {}),
      ...(options?.marker !== undefined ? { marker: options.marker } : {}),
    },
    "",
  );
}

function assertChartArrayInput(value: unknown, astPath: string): void {
  if (!isReadonlyArray(value)) {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${astPath}\`: expected array`, {
      astPath,
    });
  }
}

function compactOptionalMarks(
  marks: readonly Maybe<ChartMarkSpec>[] | undefined,
): readonly ChartMarkSpec[] | undefined {
  if (marks === undefined) return undefined;
  assertChartArrayInput(marks, "marks");
  return compactMaybe(marks);
}

export function timelineBars(options: TimelineBarsOptions): TimelineBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.values, "values");

    return normalizeTimelineBarsFields(
      {
        ...options,
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function stackedTimelineBars(options: StackedTimelineBarsOptions): StackedTimelineBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.series, "series");

    return normalizeStackedTimelineBarsFields(
      {
        ...options,
        series: compactMaybe(options.series),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function groupedBars(options: GroupedBarsOptions): GroupedBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.series, "series");

    return normalizeGroupedBarsFields(
      {
        ...options,
        series: compactMaybe(options.series),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function multiScenarioLines(options: MultiScenarioLinesOptions): MultiScenarioLinesSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.series, "series");

    return normalizeMultiScenarioLinesFields(
      {
        ...options,
        series: compactMaybe(options.series),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function varianceBridge(options: VarianceBridgeOptions): VarianceBridgeSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.steps, "steps");

    return normalizeVarianceBridgeFields(
      {
        ...options,
        steps: compactMaybe(options.steps),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function horizontalBars(options: HorizontalBarsOptions): HorizontalBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.values, "values");

    return normalizeHorizontalBarsFields(
      {
        ...options,
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function groupedHorizontalBars(
  options: GroupedHorizontalBarsOptions,
): GroupedHorizontalBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.categories, "categories");
    assertChartArrayInput(options.series, "series");

    return normalizeGroupedHorizontalBarsFields(
      {
        ...options,
        series: compactMaybe(options.series),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function footballField(options: FootballFieldOptions): FootballFieldSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertChartArrayInput(options.ranges, "ranges");

    return normalizeFootballFieldFields(
      {
        ...options,
        ranges: compactMaybe(options.ranges),
        marks: compactOptionalMarks(options.marks),
      },
      "",
      seen,
      normalizeAxisLimitsInput,
    );
  });
}

export function chart(spec: ChartSpec, options?: ChartLeafOptions): ChartNodeSpec;
export function chart(spec: ChartSpec, options?: ChartOptions): ChartNodeSpec | BoxSpec;
export function chart(spec: ChartSpec, options?: ChartOptions): ChartNodeSpec | BoxSpec {
  const normalizedSpec = normalizeChartSpec(spec, "spec");
  if (options === undefined || !hasBoxWrapperOption(options)) {
    const leaf: {
      type: "chart";
      spec: ChartSpec;
      label?: string;
    } = { type: "chart", spec: normalizedSpec };
    if (options?.label !== undefined) leaf.label = options.label;
    return leaf;
  }

  const inner: ChartNodeSpec = { type: "chart", spec: normalizedSpec };
  return wrapInBox(options, inner, "explicit");
}

export function exhibit(options: ExhibitStackOptions): StackSpec;
export function exhibit(options: ExhibitOptions): StackSpec | BoxSpec;
export function exhibit(options: ExhibitOptions): StackSpec | BoxSpec {
  const gap = options.gap !== undefined ? normalizeFiniteNumber(options.gap, "gap") : undefined;
  const headerGap =
    options.headerGap !== undefined
      ? normalizeFiniteNumber(options.headerGap, "headerGap")
      : undefined;
  const bodySize: SlotSizeSpec =
    options.bodySize !== undefined
      ? normalizeSlotSize(options.bodySize, "bodySize")
      : { type: "flex", weight: 1 };

  const title = normalizeMaybeValue(options.title);
  const subtitle = normalizeMaybeValue(options.subtitle);
  const source = normalizeMaybeValue(options.source);

  const children: FlexItemSpec[] = [];
  if (title !== undefined && subtitle !== undefined && headerGap !== undefined) {
    children.push({
      size: { type: "auto" },
      node: stack({ gap: headerGap, align: "stretch" }, [title, subtitle]),
    });
  } else {
    if (title !== undefined) {
      children.push({ size: { type: "auto" }, node: title });
    }
    if (subtitle !== undefined) {
      children.push({ size: { type: "auto" }, node: subtitle });
    }
  }

  children.push({ size: bodySize, node: options.body });

  if (source !== undefined) {
    children.push({ size: { type: "auto" }, node: source });
  }

  const wrapped = hasBoxWrapperOption(options);
  const stackOpts: {
    gap?: number;
    align: "stretch";
    label?: string;
  } = { align: "stretch" };
  if (gap !== undefined) stackOpts.gap = gap;
  if (!wrapped && options.label !== undefined) stackOpts.label = options.label;

  const innerStack = stack(stackOpts, children);
  return wrapped
    ? wrapInBox(
        options.align !== undefined ? options : { ...options, align: "stretch" },
        innerStack,
        "explicit",
      )
    : innerStack;
}
