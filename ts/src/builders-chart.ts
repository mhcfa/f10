import type { BoxWrapperOptions, Maybe } from "./builders.js";
import {
  compactMaybe,
  hasBoxWrapperOption,
  normalizeMaybeValue,
  stack,
  wrapInBox,
} from "./builders.js";
import type { AxisLimitsInput } from "./shorthands.js";
import { normalizeAxisLimitsInput } from "./shorthands.js";
import type {
  AreaSeriesSpec,
  BandMarkSpec,
  BandSpanSpec,
  BarColorMode,
  BarSeriesSpec,
  BoxSpec,
  BubblePointSpec,
  BubbleSeriesSpec,
  BubbleSizeLegendLoc,
  BubbleSpec,
  CalloutMarkSpec,
  CategoryLineMarkSpec,
  CategoryLinePosition,
  ChartLegendLoc,
  ChartMarkSpec,
  ChartMarkerShape,
  ChartNodeSpec,
  ChartSpec,
  DonutSpec,
  EndLabelMode,
  FlexItemSpec,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GroupedBarsSpec,
  GroupedHorizontalBarsSpec,
  GroupedTreemapSpec,
  GrowthArrowMarkSpec,
  HorizontalBarsSpec,
  LineOverlayMarkSpec,
  LineSeriesSpec,
  MarkLabelPlacement,
  MultiScenarioLinesSpec,
  NodeSpec,
  PieLegendLoc,
  PieSliceSpec,
  PieSpec,
  PointMarkerMarkSpec,
  PrimaryLineOverlayAxisSpec,
  ReferenceLineMarkSpec,
  SankeyLinkColorMode,
  SankeyLinkSpec,
  SankeyNodeLabelMode,
  SankeyNodeSpec,
  SankeySpec,
  SankeyStageSpec,
  ScatterPointSpec,
  ScatterSeriesSpec,
  ScatterSpec,
  SegmentLabelMode,
  SeriesMarker,
  SliceLabelMode,
  SliceLabelPlacement,
  SlotSizeSpec,
  StackedAreaSpec,
  StackedHorizontalBarsSpec,
  StackedTimelineBarsSpec,
  StackMode,
  StackSpec,
  StrokeStyle,
  TimelineBarsSpec,
  TreemapGroupSpec,
  TreemapItemSpec,
  TreemapLabelMode,
  TreemapLegendLoc,
  TreemapSort,
  TreemapSpec,
  ValueDomainMode,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
  XyAxis,
  XyBandMarkSpec,
  XyBandSpanSpec,
  XyCalloutMarkSpec,
  XyChartMarkSpec,
  XyPointMarkerMarkSpec,
  XyReferenceLineMarkSpec,
} from "./spec.js";
import {
  normalizeBandSpan,
  normalizeBarSeries,
  normalizeBubbleFields,
  normalizeBubbleSeries,
  normalizeChartSpec,
  normalizeDonutSpec,
  normalizeFootballFieldFields,
  normalizeFootballFieldRange,
  normalizeGroupedBarsFields,
  normalizeGroupedHorizontalBarsFields,
  normalizeGroupedTreemapSpec,
  normalizeHorizontalBarsFields,
  normalizeLineOverlayFields,
  normalizeLineSeries,
  normalizeMultiScenarioLinesFields,
  normalizePieSlice,
  normalizePieSpec,
  normalizeSankeyLink,
  normalizeSankeyNode,
  normalizeSankeySpec,
  normalizeSankeyStage,
  normalizeScatterFields,
  normalizeScatterSeries,
  normalizeStackedAreaFields,
  normalizeStackedHorizontalBarsFields,
  normalizeStackedTimelineBarsFields,
  normalizeTimelineBarsFields,
  normalizeTreemapGroup,
  normalizeTreemapItem,
  normalizeTreemapSpec,
  normalizeVarianceBridgeFields,
  normalizeVarianceBridgeStep,
  normalizeXyBandSpan,
} from "./validate-chart.js";
import {
  assertArrayInput,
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

export interface CategoryLineOptions {
  readonly position?: CategoryLinePosition;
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

export type AreaSeriesOptions = BarSeriesOptions;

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
  readonly categoryTickStep?: number;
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
  readonly segmentLabels?: SegmentLabelMode;
  readonly categoryTickStep?: number;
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
  readonly categoryTickStep?: number;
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
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface StackedAreaOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<AreaSeriesSpec>[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly fillOpacity?: number;
  readonly stackMode?: StackMode;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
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
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface HorizontalBarsOptions {
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly colorMode?: BarColorMode;
  readonly highlightIndex?: number;
  readonly barColor?: string;
  readonly positiveColor?: string;
  readonly negativeColor?: string;
  readonly highlightColor?: string;
  readonly barLabel?: string;
  readonly positiveLabel?: string;
  readonly negativeLabel?: string;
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

export interface StackedHorizontalBarsOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly showTotals?: boolean;
  readonly segmentLabels?: SegmentLabelMode;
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

export interface XyPointMarkerOptions {
  readonly x: number;
  readonly y: number;
  readonly shape?: ChartMarkerShape;
  readonly label?: string;
  readonly labelPlacement?: MarkLabelPlacement;
  readonly color?: string;
}

export interface XyCalloutOptions {
  readonly x: number;
  readonly y: number;
  readonly text: string;
  readonly color?: string;
}

export interface ScatterSeriesOptions {
  readonly color?: string;
  readonly shape?: ChartMarkerShape;
}

export interface BubbleSeriesOptions {
  readonly color?: string;
}

export interface ScatterOptions {
  readonly series: readonly Maybe<ScatterSeriesSpec>[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly yLim?: AxisLimitsInput;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<XyChartMarkSpec>[];
}

export interface BubbleOptions {
  readonly series: readonly Maybe<BubbleSeriesSpec>[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly yLim?: AxisLimitsInput;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly sizeLabel?: string;
  readonly sizeFmt?: string;
  readonly sizeMax?: number;
  readonly sizeLegendLoc?: BubbleSizeLegendLoc;
  readonly fillOpacity?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<XyChartMarkSpec>[];
}

export interface PieSliceOptions {
  readonly color?: string;
}

export interface PieOptions {
  readonly slices: readonly Maybe<PieSliceSpec>[];
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly sliceLabels?: SliceLabelMode;
  readonly labelPlacement?: SliceLabelPlacement;
  readonly legendLoc?: PieLegendLoc;
  readonly legendNcol?: number;
}

export interface DonutOptions {
  readonly slices: readonly Maybe<PieSliceSpec>[];
  readonly innerRadiusRatio?: number;
  readonly centerValue?: string;
  readonly centerLabel?: string;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly sliceLabels?: SliceLabelMode;
  readonly labelPlacement?: SliceLabelPlacement;
  readonly legendLoc?: PieLegendLoc;
  readonly legendNcol?: number;
}

export interface SankeyNodeOptions {
  readonly color?: string;
  readonly value?: number;
}

export interface SankeyStageOptions {
  readonly label?: string;
}

export interface SankeyLinkOptions {
  readonly color?: string;
}

export interface SankeyOptions {
  readonly stages: readonly Maybe<SankeyStageSpec>[];
  readonly links: readonly Maybe<SankeyLinkSpec>[];
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly nodeLabels?: SankeyNodeLabelMode;
  readonly linkColorMode?: SankeyLinkColorMode;
  readonly fillOpacity?: number;
}

export interface TreemapItemOptions {
  readonly color?: string;
}

export interface TreemapGroupOptions {
  readonly color?: string;
}

export interface TreemapOptions {
  readonly items: readonly Maybe<TreemapItemSpec>[];
  readonly sort?: TreemapSort;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly tileLabels?: TreemapLabelMode;
  readonly legendLoc?: TreemapLegendLoc;
  readonly legendNcol?: number;
}

export interface GroupedTreemapOptions {
  readonly groups: readonly Maybe<TreemapGroupSpec>[];
  readonly sort?: TreemapSort;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly tileLabels?: TreemapLabelMode;
  readonly groupLabels?: TreemapLabelMode;
  readonly legendLoc?: TreemapLegendLoc;
  readonly legendNcol?: number;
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

export function categoryLine(
  categoryIndex: number,
  options?: CategoryLineOptions,
): CategoryLineMarkSpec {
  const out: {
    type: "categoryLine";
    categoryIndex: number;
    position?: CategoryLinePosition;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
    lineStyle?: StrokeStyle;
  } = {
    type: "categoryLine",
    categoryIndex: normalizeFiniteNumber(categoryIndex, "categoryIndex"),
  };
  if (options?.position !== undefined) out.position = options.position;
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

function buildXyReferenceLine(
  axis: XyAxis,
  value: number,
  options?: ReferenceLineOptions,
): XyReferenceLineMarkSpec {
  const out: {
    type: "referenceLine";
    axis: XyAxis;
    value: number;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
    lineStyle?: StrokeStyle;
  } = {
    type: "referenceLine",
    axis,
    value: normalizeFiniteF64(value, "value"),
  };
  if (options?.label !== undefined) out.label = options.label;
  if (options?.labelPlacement !== undefined) out.labelPlacement = options.labelPlacement;
  if (options?.color !== undefined) out.color = options.color;
  if (options?.lineStyle !== undefined) out.lineStyle = options.lineStyle;
  return out;
}

export function xReferenceLine(
  value: number,
  options?: ReferenceLineOptions,
): XyReferenceLineMarkSpec {
  return buildXyReferenceLine("x", value, options);
}

export function yReferenceLine(
  value: number,
  options?: ReferenceLineOptions,
): XyReferenceLineMarkSpec {
  return buildXyReferenceLine("y", value, options);
}

function buildXyBand(bandSpan: XyBandSpanSpec, options?: BandOptions): XyBandMarkSpec {
  const out: {
    type: "band";
    span: XyBandSpanSpec;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
    opacity?: number;
    edgeStyle?: StrokeStyle;
  } = {
    type: "band",
    span: normalizeXyBandSpan(bandSpan, "span"),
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

export function xBand(start: number, end: number, options?: BandOptions): XyBandMarkSpec {
  return buildXyBand({ type: "x", start, end }, options);
}

export function yBand(start: number, end: number, options?: BandOptions): XyBandMarkSpec {
  return buildXyBand({ type: "y", start, end }, options);
}

export function xyPointMarker(options: XyPointMarkerOptions): XyPointMarkerMarkSpec {
  assertObjectInput(options, "");
  const out: {
    type: "pointMarker";
    x: number;
    y: number;
    shape?: ChartMarkerShape;
    label?: string;
    labelPlacement?: MarkLabelPlacement;
    color?: string;
  } = {
    type: "pointMarker",
    x: normalizeFiniteF64(options.x, "x"),
    y: normalizeFiniteF64(options.y, "y"),
  };
  if (options.shape !== undefined) out.shape = options.shape;
  if (options.label !== undefined) out.label = options.label;
  if (options.labelPlacement !== undefined) out.labelPlacement = options.labelPlacement;
  if (options.color !== undefined) out.color = options.color;
  return out;
}

export function xyCallout(options: XyCalloutOptions): XyCalloutMarkSpec {
  assertObjectInput(options, "");
  const out: {
    type: "callout";
    x: number;
    y: number;
    text: string;
    color?: string;
  } = {
    type: "callout",
    x: normalizeFiniteF64(options.x, "x"),
    y: normalizeFiniteF64(options.y, "y"),
    text: options.text,
  };
  if (options.color !== undefined) out.color = options.color;
  return out;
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

export function areaSeries(
  name: string,
  values: readonly number[],
  options?: AreaSeriesOptions,
): AreaSeriesSpec {
  return barSeries(name, values, options);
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

export function scatterSeries(
  name: string,
  points: readonly ScatterPointSpec[],
  options?: ScatterSeriesOptions,
): ScatterSeriesSpec {
  return normalizeScatterSeries(
    {
      name,
      points,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.shape !== undefined ? { shape: options.shape } : {}),
    },
    "",
  );
}

export function bubbleSeries(
  name: string,
  points: readonly BubblePointSpec[],
  options?: BubbleSeriesOptions,
): BubbleSeriesSpec {
  return normalizeBubbleSeries(
    {
      name,
      points,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function pieSlice(label: string, value: number, options?: PieSliceOptions): PieSliceSpec {
  return normalizePieSlice(
    {
      label,
      value,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function sankeyNode(id: string, label: string, options?: SankeyNodeOptions): SankeyNodeSpec {
  return normalizeSankeyNode(
    {
      id,
      label,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.value !== undefined ? { value: options.value } : {}),
    },
    "",
  );
}

export function sankeyStage(
  nodes: readonly Maybe<SankeyNodeSpec>[],
  options?: SankeyStageOptions,
): SankeyStageSpec {
  assertArrayInput(nodes, "nodes");
  return normalizeSankeyStage(
    {
      ...(options?.label !== undefined ? { label: options.label } : {}),
      nodes: compactMaybe(nodes),
    },
    "",
  );
}

export function sankeyLink(
  source: string,
  target: string,
  value: number,
  options?: SankeyLinkOptions,
): SankeyLinkSpec {
  return normalizeSankeyLink(
    {
      source,
      target,
      value,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function treemapItem(
  label: string,
  value: number,
  options?: TreemapItemOptions,
): TreemapItemSpec {
  return normalizeTreemapItem(
    {
      label,
      value,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function treemapGroup(
  label: string,
  items: readonly Maybe<TreemapItemSpec>[],
  options?: TreemapGroupOptions,
): TreemapGroupSpec {
  assertArrayInput(items, "items");
  return normalizeTreemapGroup(
    {
      label,
      items: compactMaybe(items),
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

function compactOptionalMarks<TMark>(
  marks: readonly Maybe<TMark>[] | undefined,
): readonly TMark[] | undefined {
  if (marks === undefined) return undefined;
  assertArrayInput(marks, "marks");
  return compactMaybe(marks);
}

export function timelineBars(options: TimelineBarsOptions): TimelineBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.values, "values");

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
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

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
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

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
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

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

export function stackedArea(options: StackedAreaOptions): StackedAreaSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

    return normalizeStackedAreaFields(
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
    assertArrayInput(options.steps, "steps");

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
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.values, "values");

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
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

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

export function stackedHorizontalBars(
  options: StackedHorizontalBarsOptions,
): StackedHorizontalBarsSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.series, "series");

    return normalizeStackedHorizontalBarsFields(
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
    assertArrayInput(options.ranges, "ranges");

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

export function scatter(options: ScatterOptions): ScatterSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.series, "series");

    return normalizeScatterFields(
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

export function bubble(options: BubbleOptions): BubbleSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.series, "series");

    return normalizeBubbleFields(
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

export function pie(options: PieOptions): PieSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.slices, "slices");

    return normalizePieSpec(
      {
        ...options,
        slices: compactMaybe(options.slices),
      },
      "",
      seen,
    );
  });
}

export function donut(options: DonutOptions): DonutSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.slices, "slices");

    return normalizeDonutSpec(
      {
        ...options,
        slices: compactMaybe(options.slices),
      },
      "",
      seen,
    );
  });
}

export function sankey(options: SankeyOptions): SankeySpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.stages, "stages");
    assertArrayInput(options.links, "links");

    return normalizeSankeySpec(
      {
        ...options,
        stages: compactMaybe(options.stages),
        links: compactMaybe(options.links),
      },
      "",
      seen,
    );
  });
}

export function treemap(options: TreemapOptions): TreemapSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.items, "items");

    return normalizeTreemapSpec(
      {
        ...options,
        items: compactMaybe(options.items),
      },
      "",
      seen,
    );
  });
}

export function groupedTreemap(options: GroupedTreemapOptions): GroupedTreemapSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertArrayInput(options.groups, "groups");

    return normalizeGroupedTreemapSpec(
      {
        ...options,
        groups: compactMaybe(options.groups),
      },
      "",
      seen,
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
