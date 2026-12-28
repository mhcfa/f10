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
  BarHighlightSpec,
  BarSeriesSpec,
  BarStyle,
  BoxSpec,
  BubblePointSpec,
  BubbleSeriesSpec,
  BubbleSizeLegendLoc,
  BubbleSizeLegendStyle,
  BubbleSpec,
  CalloutLeaderStyle,
  CalloutMarkSpec,
  CalloutPointer,
  CalloutStyle,
  CartesianChromeOptions,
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
  FootballFieldColorMode,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  FootballFieldStyle,
  GroupedBarsSpec,
  GroupedHorizontalBarsSpec,
  GroupedTreemapSpec,
  GrowthArrowMarkSpec,
  GrowthArrowStyle,
  HorizontalBarsSpec,
  HorizontalCartesianChromeOptions,
  LineGapMode,
  LineInterpolation,
  LineOverlayMarkSpec,
  LineSeriesSpec,
  MarkLabelPlacement,
  MarkerPlacement,
  MultiScenarioLinesSpec,
  NodeSpec,
  NumericScaleKind,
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
  SeriesEmphasis,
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
  TreemapPercentBase,
  TreemapSort,
  TreemapSpec,
  TreemapTiling,
  ValueDomainMode,
  ValueLabelPlacement,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
  XyAxis,
  XyBandMarkSpec,
  XyBandSpanSpec,
  XyCalloutMarkSpec,
  XyChartMarkSpec,
  XyChromeOptions,
  XyLinePointSpec,
  XyLineSeriesSpec,
  XyLinesSpec,
  XyPointMarkerMarkSpec,
  XyReferenceLineMarkSpec,
} from "./spec.js";
import {
  BUBBLE_KEYS,
  DONUT_KEYS,
  FOOTBALL_FIELD_KEYS,
  GROUPED_BARS_KEYS,
  GROUPED_HORIZONTAL_BARS_KEYS,
  GROUPED_TREEMAP_KEYS,
  HORIZONTAL_BARS_KEYS,
  MULTI_SCENARIO_LINES_KEYS,
  PIE_KEYS,
  SANKEY_KEYS,
  SCATTER_KEYS,
  STACKED_AREA_KEYS,
  STACKED_HORIZONTAL_BARS_KEYS,
  STACKED_TIMELINE_BARS_KEYS,
  TIMELINE_BARS_KEYS,
  TREEMAP_KEYS,
  VARIANCE_BRIDGE_KEYS,
  XY_LINES_KEYS,
  normalizeAreaSeries,
  normalizeBandSpan,
  normalizeBarHighlight,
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
  normalizeXyLineSeries,
  normalizeXyLinesFields,
} from "./validate-chart.js";
import {
  assertAllowedKeys,
  assertArrayInput,
  assertObjectWithKeys,
  assertOptionalId,
  assertOptionalObjectWithKeys,
  getOwnProperty,
  keysOf,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  normalizeSlotSize,
  withObjectCycleGuard,
} from "./validate.js";

export type ChartBoxOptions = BoxWrapperOptions;
export type ExhibitBoxOptions = BoxWrapperOptions;

export type ChartLeafOptions = { readonly id?: string; readonly label?: string } & {
  readonly [K in keyof ChartBoxOptions]?: never;
};

export type ChartOptions = { readonly id?: string; readonly label?: string } & ChartBoxOptions;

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
  readonly style?: CalloutStyle;
  readonly leaderStyle?: CalloutLeaderStyle;
  readonly pointer?: CalloutPointer;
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
  readonly style?: GrowthArrowStyle;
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
  readonly interpolation?: LineInterpolation;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
  readonly showValues?: boolean;
}

export interface BarHighlightOptions {
  readonly label?: string;
}

export interface BridgeStepOptions {
  readonly color?: string;
  readonly valueLabel?: string;
}

export interface BarSeriesOptions {
  readonly color?: string;
  readonly valueLabels?: readonly (string | null)[];
}

export interface AreaSeriesOptions {
  readonly color?: string;
}

export interface LineSeriesOptions {
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
}

export interface TimelineBarsOptions extends CartesianChromeOptions {
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly style?: BarStyle;
  readonly forecastStart?: number;
  readonly actualColor?: string;
  readonly forecastColor?: string;
  readonly actualLabel?: string;
  readonly forecastLabel?: string;
  readonly highlights?: readonly Maybe<BarHighlightSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly valueLabels?: readonly (string | null)[];
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface StackedTimelineBarsOptions extends CartesianChromeOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showTotals?: boolean;
  readonly totalLabels?: readonly (string | null)[];
  readonly segmentLabels?: SegmentLabelMode;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface GroupedBarsOptions extends CartesianChromeOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface MultiScenarioLinesOptions extends CartesianChromeOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<LineSeriesSpec>[];
  readonly forecastStart?: number;
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly yLim?: AxisLimitsInput;
  readonly domainMode?: ValueDomainMode;
  readonly gapMode?: LineGapMode;
  readonly interpolation?: LineInterpolation;
  readonly endLabels?: EndLabelMode;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface StackedAreaOptions extends CartesianChromeOptions {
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

export interface VarianceBridgeOptions extends CartesianChromeOptions {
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
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly categoryTickStep?: number;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface HorizontalBarsOptions extends HorizontalCartesianChromeOptions {
  readonly categories: readonly string[];
  readonly values: readonly number[];
  readonly style?: BarStyle;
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
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly valueLabels?: readonly (string | null)[];
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface GroupedHorizontalBarsOptions extends HorizontalCartesianChromeOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly showValues?: boolean;
  readonly valueLabelPlacement?: ValueLabelPlacement;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface StackedHorizontalBarsOptions extends HorizontalCartesianChromeOptions {
  readonly categories: readonly string[];
  readonly series: readonly Maybe<BarSeriesSpec>[];
  readonly axisLabel?: string;
  readonly valueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly showTotals?: boolean;
  readonly totalLabels?: readonly (string | null)[];
  readonly segmentLabels?: SegmentLabelMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<ChartMarkSpec>[];
}

export interface FootballFieldRangeOptions {
  readonly midpoint?: number;
  readonly color?: string;
  readonly lowColor?: string;
  readonly highColor?: string;
}

export interface FootballFieldOptions extends HorizontalCartesianChromeOptions {
  readonly ranges: readonly Maybe<FootballFieldRangeSpec>[];
  readonly style?: FootballFieldStyle;
  readonly colorMode?: FootballFieldColorMode;
  readonly barColor?: string;
  readonly lowColor?: string;
  readonly highColor?: string;
  readonly midpointColor?: string;
  readonly rangeLabel?: string;
  readonly lowLabel?: string;
  readonly highLabel?: string;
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
  readonly style?: CalloutStyle;
  readonly leaderStyle?: CalloutLeaderStyle;
  readonly pointer?: CalloutPointer;
}

export interface ScatterSeriesOptions {
  readonly color?: string;
  readonly shape?: ChartMarkerShape;
}

export interface BubbleSeriesOptions {
  readonly color?: string;
}

export interface XyLineSeriesOptions {
  readonly color?: string;
  readonly lineStyle?: StrokeStyle;
  readonly marker?: SeriesMarker;
  readonly emphasis?: SeriesEmphasis;
  readonly markerPlacement?: MarkerPlacement;
}

export interface ScatterOptions extends XyChromeOptions {
  readonly series: readonly Maybe<ScatterSeriesSpec>[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly yLim?: AxisLimitsInput;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<XyChartMarkSpec>[];
}

export interface XyLinesOptions extends XyChromeOptions {
  readonly series: readonly Maybe<XyLineSeriesSpec>[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly yLim?: AxisLimitsInput;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly interpolation?: LineInterpolation;
  readonly endLabels?: EndLabelMode;
  readonly legendLoc?: ChartLegendLoc;
  readonly legendNcol?: number;
  readonly marks?: readonly Maybe<XyChartMarkSpec>[];
}

export interface BubbleOptions extends XyChromeOptions {
  readonly series: readonly Maybe<BubbleSeriesSpec>[];
  readonly xAxisLabel?: string;
  readonly yAxisLabel?: string;
  readonly xValueFmt?: string;
  readonly yValueFmt?: string;
  readonly xLim?: AxisLimitsInput;
  readonly yLim?: AxisLimitsInput;
  readonly xDomainMode?: ValueDomainMode;
  readonly yDomainMode?: ValueDomainMode;
  readonly xScale?: NumericScaleKind;
  readonly yScale?: NumericScaleKind;
  readonly sizeLabel?: string;
  readonly sizeFmt?: string;
  readonly sizeMax?: number;
  readonly sizeLegendLoc?: BubbleSizeLegendLoc;
  readonly sizeLegendStyle?: BubbleSizeLegendStyle;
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
  readonly tiling?: TreemapTiling;
  readonly sort?: TreemapSort;
  readonly valueFmt?: string;
  readonly percentFmt?: string;
  readonly tileLabels?: TreemapLabelMode;
  readonly tilePercentBase?: TreemapPercentBase;
  readonly groupLabels?: TreemapLabelMode;
  readonly showGroupTotals?: boolean;
  readonly legendLoc?: TreemapLegendLoc;
  readonly legendNcol?: number;
}

export interface ExhibitStackBaseOptions {
  readonly id?: string;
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

const CHART_OPTIONS_KEYS = keysOf<ChartOptions>({
  id: true,
  label: true,
  width: true,
  height: true,
  maxWidth: true,
  aspect: true,
  padding: true,
  fill: true,
  stroke: true,
  radius: true,
  clip: true,
  opacity: true,
  align: true,
  valign: true,
  theme: true,
  anchor: true,
});
const EXHIBIT_OPTIONS_KEYS = keysOf<ExhibitOptions>({
  id: true,
  title: true,
  subtitle: true,
  body: true,
  source: true,
  gap: true,
  headerGap: true,
  bodySize: true,
  label: true,
  width: true,
  height: true,
  maxWidth: true,
  aspect: true,
  padding: true,
  fill: true,
  stroke: true,
  radius: true,
  clip: true,
  opacity: true,
  align: true,
  valign: true,
  theme: true,
  anchor: true,
});
const REFERENCE_LINE_OPTIONS_KEYS = keysOf<ReferenceLineOptions>({
  label: true,
  labelPlacement: true,
  color: true,
  lineStyle: true,
});
const CATEGORY_LINE_OPTIONS_KEYS = keysOf<CategoryLineOptions>({
  position: true,
  label: true,
  labelPlacement: true,
  color: true,
  lineStyle: true,
});
const BAND_OPTIONS_KEYS = keysOf<BandOptions>({
  label: true,
  labelPlacement: true,
  color: true,
  opacity: true,
  edgeStyle: true,
});
const POINT_MARKER_OPTIONS_KEYS = keysOf<PointMarkerOptions>({
  categoryIndex: true,
  value: true,
  shape: true,
  label: true,
  labelPlacement: true,
  color: true,
});
const CALLOUT_OPTIONS_KEYS = keysOf<CalloutOptions>({
  categoryIndex: true,
  value: true,
  text: true,
  color: true,
  style: true,
  leaderStyle: true,
  pointer: true,
});
const GROWTH_ARROW_OPTIONS_KEYS = keysOf<GrowthArrowOptions>({
  startIndex: true,
  endIndex: true,
  startSeriesIndex: true,
  endSeriesIndex: true,
  startValue: true,
  endValue: true,
  label: true,
  color: true,
  style: true,
});
const XY_POINT_MARKER_OPTIONS_KEYS = keysOf<XyPointMarkerOptions>({
  x: true,
  y: true,
  shape: true,
  label: true,
  labelPlacement: true,
  color: true,
});
const XY_CALLOUT_OPTIONS_KEYS = keysOf<XyCalloutOptions>({
  x: true,
  y: true,
  text: true,
  color: true,
  style: true,
  leaderStyle: true,
  pointer: true,
});
const FOOTBALL_FIELD_RANGE_OPTIONS_KEYS = keysOf<FootballFieldRangeOptions>({
  midpoint: true,
  color: true,
  lowColor: true,
  highColor: true,
});
const BAR_HIGHLIGHT_OPTIONS_KEYS = keysOf<BarHighlightOptions>({ label: true });
const BRIDGE_STEP_OPTIONS_KEYS = keysOf<BridgeStepOptions>({ color: true, valueLabel: true });
const BAR_SERIES_OPTIONS_KEYS = keysOf<BarSeriesOptions>({ color: true, valueLabels: true });
const AREA_SERIES_OPTIONS_KEYS = keysOf<AreaSeriesOptions>({ color: true });
const LINE_SERIES_OPTIONS_KEYS = keysOf<LineSeriesOptions>({
  color: true,
  lineStyle: true,
  marker: true,
  emphasis: true,
  markerPlacement: true,
});
const SCATTER_SERIES_OPTIONS_KEYS = keysOf<ScatterSeriesOptions>({
  color: true,
  shape: true,
});
const BUBBLE_SERIES_OPTIONS_KEYS = keysOf<BubbleSeriesOptions>({ color: true });
const XY_LINE_SERIES_OPTIONS_KEYS = keysOf<XyLineSeriesOptions>({
  color: true,
  lineStyle: true,
  marker: true,
  emphasis: true,
  markerPlacement: true,
});
const PIE_SLICE_OPTIONS_KEYS = keysOf<PieSliceOptions>({ color: true });
const SANKEY_NODE_OPTIONS_KEYS = keysOf<SankeyNodeOptions>({ color: true, value: true });
const SANKEY_STAGE_OPTIONS_KEYS = keysOf<SankeyStageOptions>({ label: true });
const SANKEY_LINK_OPTIONS_KEYS = keysOf<SankeyLinkOptions>({ color: true });
const TREEMAP_ITEM_OPTIONS_KEYS = keysOf<TreemapItemOptions>({ color: true });
const TREEMAP_GROUP_OPTIONS_KEYS = keysOf<TreemapGroupOptions>({ color: true });

// ---------------------------------------------------------------------------
// Chart & Exhibit builders
// ---------------------------------------------------------------------------

export function referenceLine(
  value: number,
  options?: ReferenceLineOptions,
): ReferenceLineMarkSpec {
  assertOptionalObjectWithKeys(options, REFERENCE_LINE_OPTIONS_KEYS, "referenceLine", "");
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
  assertOptionalObjectWithKeys(options, CATEGORY_LINE_OPTIONS_KEYS, "categoryLine", "");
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

function buildBand(bandSpan: BandSpanSpec, context: string, options?: BandOptions): BandMarkSpec {
  assertOptionalObjectWithKeys(options, BAND_OPTIONS_KEYS, context, "");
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
  return buildBand({ type: "value", start, end }, "valueBand", options);
}

export function categoryBand(
  startIndex: number,
  endIndex: number,
  options?: BandOptions,
): BandMarkSpec {
  return buildBand({ type: "category", startIndex, endIndex }, "categoryBand", options);
}

export function pointMarker(options: PointMarkerOptions): PointMarkerMarkSpec {
  assertObjectWithKeys(options, POINT_MARKER_OPTIONS_KEYS, "pointMarker", "");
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
  assertObjectWithKeys(options, CALLOUT_OPTIONS_KEYS, "callout", "");
  const out: {
    type: "callout";
    categoryIndex: number;
    value: number;
    text: string;
    color?: string;
    style?: CalloutStyle;
    leaderStyle?: CalloutLeaderStyle;
    pointer?: CalloutPointer;
  } = {
    type: "callout",
    categoryIndex: normalizeFiniteNumber(options.categoryIndex, "categoryIndex"),
    value: normalizeFiniteF64(options.value, "value"),
    text: options.text,
  };
  if (options.color !== undefined) out.color = options.color;
  if (options.style !== undefined) out.style = options.style;
  if (options.leaderStyle !== undefined) out.leaderStyle = options.leaderStyle;
  if (options.pointer !== undefined) out.pointer = options.pointer;
  return out;
}

export function growthArrow(options: GrowthArrowOptions): GrowthArrowMarkSpec {
  assertObjectWithKeys(options, GROWTH_ARROW_OPTIONS_KEYS, "growthArrow", "");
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
    style?: GrowthArrowStyle;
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
  if (options.style !== undefined) out.style = options.style;
  return out;
}

export function lineOverlay(options: LineOverlayOptions): LineOverlayMarkSpec {
  return normalizeLineOverlayFields(options, "", new Set(), normalizeAxisLimitsInput, "options");
}

function buildXyReferenceLine(
  axis: XyAxis,
  value: number,
  options?: ReferenceLineOptions,
): XyReferenceLineMarkSpec {
  assertOptionalObjectWithKeys(
    options,
    REFERENCE_LINE_OPTIONS_KEYS,
    axis === "x" ? "xReferenceLine" : "yReferenceLine",
    "",
  );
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
  assertOptionalObjectWithKeys(
    options,
    BAND_OPTIONS_KEYS,
    bandSpan.type === "x" ? "xBand" : "yBand",
    "",
  );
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
  assertObjectWithKeys(options, XY_POINT_MARKER_OPTIONS_KEYS, "xyPointMarker", "");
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
  assertObjectWithKeys(options, XY_CALLOUT_OPTIONS_KEYS, "xyCallout", "");
  const out: {
    type: "callout";
    x: number;
    y: number;
    text: string;
    color?: string;
    style?: CalloutStyle;
    leaderStyle?: CalloutLeaderStyle;
    pointer?: CalloutPointer;
  } = {
    type: "callout",
    x: normalizeFiniteF64(options.x, "x"),
    y: normalizeFiniteF64(options.y, "y"),
    text: options.text,
  };
  if (options.color !== undefined) out.color = options.color;
  if (options.style !== undefined) out.style = options.style;
  if (options.leaderStyle !== undefined) out.leaderStyle = options.leaderStyle;
  if (options.pointer !== undefined) out.pointer = options.pointer;
  return out;
}

export function barHighlight(
  indices: readonly number[],
  color: string,
  options?: BarHighlightOptions,
): BarHighlightSpec {
  assertOptionalObjectWithKeys(options, BAR_HIGHLIGHT_OPTIONS_KEYS, "barHighlight", "");
  return normalizeBarHighlight(
    {
      indices,
      color,
      ...(options?.label !== undefined ? { label: options.label } : {}),
    },
    "",
  );
}

export function bridgeTotal(
  label: string,
  value: number,
  options?: BridgeStepOptions,
): VarianceBridgeStepSpec {
  assertOptionalObjectWithKeys(options, BRIDGE_STEP_OPTIONS_KEYS, "bridgeTotal", "");
  return normalizeVarianceBridgeStep(
    {
      label,
      kind: "total",
      value,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.valueLabel !== undefined ? { valueLabel: options.valueLabel } : {}),
    },
    "",
  );
}

export function bridgeDelta(
  label: string,
  value: number,
  options?: BridgeStepOptions,
): VarianceBridgeStepSpec {
  assertOptionalObjectWithKeys(options, BRIDGE_STEP_OPTIONS_KEYS, "bridgeDelta", "");
  return normalizeVarianceBridgeStep(
    {
      label,
      kind: "delta",
      value,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.valueLabel !== undefined ? { valueLabel: options.valueLabel } : {}),
    },
    "",
  );
}

export function footballFieldRange(
  label: string,
  low: number,
  high: number,
  options?: FootballFieldRangeOptions,
): FootballFieldRangeSpec {
  assertOptionalObjectWithKeys(
    options,
    FOOTBALL_FIELD_RANGE_OPTIONS_KEYS,
    "footballFieldRange",
    "",
  );
  return normalizeFootballFieldRange(
    {
      label,
      low,
      high,
      ...(options?.midpoint !== undefined ? { midpoint: options.midpoint } : {}),
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.lowColor !== undefined ? { lowColor: options.lowColor } : {}),
      ...(options?.highColor !== undefined ? { highColor: options.highColor } : {}),
    },
    "",
  );
}

export function barSeries(
  name: string,
  values: readonly number[],
  options?: BarSeriesOptions,
): BarSeriesSpec {
  assertOptionalObjectWithKeys(options, BAR_SERIES_OPTIONS_KEYS, "barSeries", "");
  return normalizeBarSeries(
    {
      name,
      values,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.valueLabels !== undefined ? { valueLabels: options.valueLabels } : {}),
    },
    "",
  );
}

export function areaSeries(
  name: string,
  values: readonly number[],
  options?: AreaSeriesOptions,
): AreaSeriesSpec {
  assertOptionalObjectWithKeys(options, AREA_SERIES_OPTIONS_KEYS, "areaSeries", "");
  return normalizeAreaSeries(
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
  assertOptionalObjectWithKeys(options, LINE_SERIES_OPTIONS_KEYS, "lineSeries", "");
  return normalizeLineSeries(
    {
      name,
      values,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.lineStyle !== undefined ? { lineStyle: options.lineStyle } : {}),
      ...(options?.marker !== undefined ? { marker: options.marker } : {}),
      ...(options?.emphasis !== undefined ? { emphasis: options.emphasis } : {}),
      ...(options?.markerPlacement !== undefined
        ? { markerPlacement: options.markerPlacement }
        : {}),
    },
    "",
  );
}

export function scatterSeries(
  name: string,
  points: readonly ScatterPointSpec[],
  options?: ScatterSeriesOptions,
): ScatterSeriesSpec {
  assertOptionalObjectWithKeys(options, SCATTER_SERIES_OPTIONS_KEYS, "scatterSeries", "");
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
  assertOptionalObjectWithKeys(options, BUBBLE_SERIES_OPTIONS_KEYS, "bubbleSeries", "");
  return normalizeBubbleSeries(
    {
      name,
      points,
      ...(options?.color !== undefined ? { color: options.color } : {}),
    },
    "",
  );
}

export function xyLineSeries(
  name: string,
  points: readonly XyLinePointSpec[],
  options?: XyLineSeriesOptions,
): XyLineSeriesSpec {
  assertOptionalObjectWithKeys(options, XY_LINE_SERIES_OPTIONS_KEYS, "xyLineSeries", "");
  return normalizeXyLineSeries(
    {
      name,
      points,
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.lineStyle !== undefined ? { lineStyle: options.lineStyle } : {}),
      ...(options?.marker !== undefined ? { marker: options.marker } : {}),
      ...(options?.emphasis !== undefined ? { emphasis: options.emphasis } : {}),
      ...(options?.markerPlacement !== undefined
        ? { markerPlacement: options.markerPlacement }
        : {}),
    },
    "",
  );
}

export function pieSlice(label: string, value: number, options?: PieSliceOptions): PieSliceSpec {
  assertOptionalObjectWithKeys(options, PIE_SLICE_OPTIONS_KEYS, "pieSlice", "");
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
  assertOptionalObjectWithKeys(options, SANKEY_NODE_OPTIONS_KEYS, "sankeyNode", "");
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
  assertOptionalObjectWithKeys(options, SANKEY_STAGE_OPTIONS_KEYS, "sankeyStage", "");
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
  assertOptionalObjectWithKeys(options, SANKEY_LINK_OPTIONS_KEYS, "sankeyLink", "");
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
  assertOptionalObjectWithKeys(options, TREEMAP_ITEM_OPTIONS_KEYS, "treemapItem", "");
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
  assertOptionalObjectWithKeys(options, TREEMAP_GROUP_OPTIONS_KEYS, "treemapGroup", "");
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
    assertAllowedKeys(options, TIMELINE_BARS_KEYS.options, "timelineBars", "");
    assertArrayInput(options.categories, "categories");
    assertArrayInput(options.values, "values");
    let highlights: readonly BarHighlightSpec[] | undefined;
    if (options.highlights !== undefined) {
      assertArrayInput(options.highlights, "highlights");
      highlights = compactMaybe(options.highlights);
    }

    return normalizeTimelineBarsFields(
      {
        ...options,
        highlights,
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
    assertAllowedKeys(options, STACKED_TIMELINE_BARS_KEYS.options, "stackedTimelineBars", "");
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
    assertAllowedKeys(options, GROUPED_BARS_KEYS.options, "groupedBars", "");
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
    assertAllowedKeys(options, MULTI_SCENARIO_LINES_KEYS.options, "multiScenarioLines", "");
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
    assertAllowedKeys(options, STACKED_AREA_KEYS.options, "stackedArea", "");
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
    assertAllowedKeys(options, VARIANCE_BRIDGE_KEYS.options, "varianceBridge", "");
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
    assertAllowedKeys(options, HORIZONTAL_BARS_KEYS.options, "horizontalBars", "");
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
    assertAllowedKeys(options, GROUPED_HORIZONTAL_BARS_KEYS.options, "groupedHorizontalBars", "");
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
    assertAllowedKeys(options, STACKED_HORIZONTAL_BARS_KEYS.options, "stackedHorizontalBars", "");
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
    assertAllowedKeys(options, FOOTBALL_FIELD_KEYS.options, "footballField", "");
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
    assertAllowedKeys(options, SCATTER_KEYS.options, "scatter", "");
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
    assertAllowedKeys(options, BUBBLE_KEYS.options, "bubble", "");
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

export function xyLines(options: XyLinesOptions): XyLinesSpec {
  const seen = new Set<object>();
  return withObjectCycleGuard(options, "", seen, () => {
    assertAllowedKeys(options, XY_LINES_KEYS.options, "xyLines", "");
    assertArrayInput(options.series, "series");

    return normalizeXyLinesFields(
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
    assertAllowedKeys(options, PIE_KEYS.options, "pie", "");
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
    assertAllowedKeys(options, DONUT_KEYS.options, "donut", "");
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
    assertAllowedKeys(options, SANKEY_KEYS.options, "sankey", "");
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
    assertAllowedKeys(options, TREEMAP_KEYS.options, "treemap", "");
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
    assertAllowedKeys(options, GROUPED_TREEMAP_KEYS.options, "groupedTreemap", "");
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
  assertOptionalObjectWithKeys(options, CHART_OPTIONS_KEYS, "chart", "");
  if (options === undefined || !hasBoxWrapperOption(options)) {
    const leaf: {
      type: "chart";
      id?: string;
      spec: ChartSpec;
      label?: string;
    } = { type: "chart", spec: normalizedSpec };
    const id = options !== undefined ? assertOptionalId(getOwnProperty(options, "id")) : undefined;
    if (id !== undefined) leaf.id = id;
    if (options?.label !== undefined) leaf.label = options.label;
    return leaf;
  }

  const inner: ChartNodeSpec = { type: "chart", spec: normalizedSpec };
  return wrapInBox(options, inner, "explicit");
}

export function exhibit(options: ExhibitStackOptions): StackSpec;
export function exhibit(options: ExhibitOptions): StackSpec | BoxSpec;
export function exhibit(options: ExhibitOptions): StackSpec | BoxSpec {
  assertObjectWithKeys(options, EXHIBIT_OPTIONS_KEYS, "exhibit", "");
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
    id?: string;
    gap?: number;
    align: "stretch";
    label?: string;
  } = { align: "stretch" };
  if (gap !== undefined) stackOpts.gap = gap;
  if (!wrapped) {
    const id = assertOptionalId(getOwnProperty(options, "id"));
    if (id !== undefined) stackOpts.id = id;
    if (options.label !== undefined) stackOpts.label = options.label;
  }

  const innerStack = stack(stackOpts, children);
  return wrapped
    ? wrapInBox(
        options.align !== undefined ? options : { ...options, align: "stretch" },
        innerStack,
        "explicit",
      )
    : innerStack;
}
