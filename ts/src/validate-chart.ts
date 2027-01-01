import { F10Error } from "./errors.js";
import type {
  AreaSeriesSpec,
  AxisLimitsSpec,
  BandMarkSpec,
  BandSpanSpec,
  BarColorMode,
  BarHighlightSpec,
  BarSeriesSpec,
  BarStyle,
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
  CategoryBandSpanSpec,
  CategoryLineMarkSpec,
  CategoryLinePosition,
  ChartLegendLoc,
  ChartMarkSpec,
  ChartMarkerShape,
  ChartSpec,
  ChartVisibility,
  DonutSpec,
  EndLabelMode,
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
  LineOverlayAxisSpec,
  LineOverlayMarkSpec,
  LineSeriesSpec,
  MarkLabelPlacement,
  MarkerPlacement,
  MultiScenarioLinesSpec,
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
  SecondaryLineOverlayAxisSpec,
  SegmentLabelMode,
  SeriesEmphasis,
  SeriesMarker,
  SliceLabelMode,
  SliceLabelPlacement,
  StackedAreaSpec,
  StackedHorizontalBarsSpec,
  StackedTimelineBarsSpec,
  StackMode,
  StrokeStyle,
  TickUnitMode,
  TimelineBarsSpec,
  TreemapGroupSpec,
  TreemapItemSpec,
  TreemapLabelMode,
  TreemapLegendLoc,
  TreemapPercentBase,
  TreemapSort,
  TreemapSpec,
  TreemapTiling,
  ValueBandSpanSpec,
  ValueDomainMode,
  ValueLabelPlacement,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
  XAxisPosition,
  XBandSpanSpec,
  XyAxis,
  XyBandMarkSpec,
  XyBandSpanSpec,
  XyCalloutMarkSpec,
  XyChartMarkSpec,
  XyChromeOptions,
  XyGridlinesMode,
  XyLinePointSpec,
  XyLineSeriesSpec,
  XyLinesSpec,
  XyPointMarkerMarkSpec,
  XyReferenceLineMarkSpec,
  XyTickMarksMode,
  XyZeroBaselineMode,
  YBandSpanSpec,
} from "./spec.js";
import {
  assertAllowedKeys,
  assertArrayInput,
  assertNeverTag,
  assertObjectInput,
  joinAstPath,
  keysOf,
  mapDense,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  withCycleGuard,
  withObjectCycleGuard,
} from "./validate.js";

export type KeyMode = "options" | "spec";

interface TaggedKeySets {
  readonly options: ReadonlySet<string>;
  readonly spec: ReadonlySet<string>;
}

function taggedKeys<TSpec extends { readonly type: string }>(
  optionKeys: Readonly<Record<Exclude<keyof TSpec, "type">, true>>,
): TaggedKeySets {
  const options = new Set(Object.keys(optionKeys));
  const spec = new Set(["type", ...options]);
  return { options, spec };
}

const AXIS_LIMITS_KEYS = keysOf<AxisLimitsSpec>({ min: true, max: true });
const VALUE_BAND_SPAN_KEYS = keysOf<ValueBandSpanSpec>({ type: true, start: true, end: true });
const CATEGORY_BAND_SPAN_KEYS = keysOf<CategoryBandSpanSpec>({
  type: true,
  startIndex: true,
  endIndex: true,
});
const X_BAND_SPAN_KEYS = keysOf<XBandSpanSpec>({ type: true, start: true, end: true });
const Y_BAND_SPAN_KEYS = keysOf<YBandSpanSpec>({ type: true, start: true, end: true });
const XY_REFERENCE_LINE_MARK_KEYS = keysOf<XyReferenceLineMarkSpec>({
  type: true,
  axis: true,
  value: true,
  label: true,
  labelPlacement: true,
  color: true,
  lineStyle: true,
});
const XY_BAND_MARK_KEYS = keysOf<XyBandMarkSpec>({
  type: true,
  span: true,
  label: true,
  labelPlacement: true,
  color: true,
  opacity: true,
  edgeStyle: true,
});
const XY_POINT_MARKER_MARK_KEYS = keysOf<XyPointMarkerMarkSpec>({
  type: true,
  x: true,
  y: true,
  shape: true,
  label: true,
  labelPlacement: true,
  color: true,
});
const XY_CALLOUT_MARK_KEYS = keysOf<XyCalloutMarkSpec>({
  type: true,
  x: true,
  y: true,
  text: true,
  color: true,
  style: true,
  leaderStyle: true,
  pointer: true,
});
const PRIMARY_LINE_OVERLAY_AXIS_KEYS = keysOf<PrimaryLineOverlayAxisSpec>({ type: true });
const SECONDARY_LINE_OVERLAY_AXIS_KEYS = keysOf<SecondaryLineOverlayAxisSpec>({
  type: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  domainMode: true,
});
const LINE_OVERLAY_KEYS = taggedKeys<LineOverlayMarkSpec>({
  values: true,
  axis: true,
  label: true,
  color: true,
  lineStyle: true,
  interpolation: true,
  marker: true,
  emphasis: true,
  markerPlacement: true,
  showValues: true,
});
const REFERENCE_LINE_MARK_KEYS = keysOf<ReferenceLineMarkSpec>({
  type: true,
  value: true,
  label: true,
  labelPlacement: true,
  color: true,
  lineStyle: true,
});
const CATEGORY_LINE_MARK_KEYS = keysOf<CategoryLineMarkSpec>({
  type: true,
  categoryIndex: true,
  position: true,
  label: true,
  labelPlacement: true,
  color: true,
  lineStyle: true,
});
const BAND_MARK_KEYS = keysOf<BandMarkSpec>({
  type: true,
  span: true,
  label: true,
  labelPlacement: true,
  color: true,
  opacity: true,
  edgeStyle: true,
});
const POINT_MARKER_MARK_KEYS = keysOf<PointMarkerMarkSpec>({
  type: true,
  categoryIndex: true,
  value: true,
  shape: true,
  label: true,
  labelPlacement: true,
  color: true,
});
const CALLOUT_MARK_KEYS = keysOf<CalloutMarkSpec>({
  type: true,
  categoryIndex: true,
  value: true,
  text: true,
  color: true,
  style: true,
  leaderStyle: true,
  pointer: true,
});
const GROWTH_ARROW_MARK_KEYS = keysOf<GrowthArrowMarkSpec>({
  type: true,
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
const AREA_SERIES_KEYS = keysOf<AreaSeriesSpec>({ name: true, values: true, color: true });
const BAR_SERIES_KEYS = keysOf<BarSeriesSpec>({
  name: true,
  values: true,
  color: true,
  valueLabels: true,
});
const BAR_HIGHLIGHT_KEYS = keysOf<BarHighlightSpec>({ indices: true, color: true, label: true });
const LINE_SERIES_KEYS = keysOf<LineSeriesSpec>({
  name: true,
  values: true,
  color: true,
  lineStyle: true,
  marker: true,
  emphasis: true,
  markerPlacement: true,
});
const VARIANCE_BRIDGE_STEP_KEYS = keysOf<VarianceBridgeStepSpec>({
  label: true,
  kind: true,
  value: true,
  color: true,
  valueLabel: true,
});
const FOOTBALL_FIELD_RANGE_KEYS = keysOf<FootballFieldRangeSpec>({
  label: true,
  low: true,
  high: true,
  midpoint: true,
  color: true,
  lowColor: true,
  highColor: true,
});
const SCATTER_POINT_KEYS = keysOf<ScatterPointSpec>({ x: true, y: true, label: true });
const SCATTER_SERIES_KEYS = keysOf<ScatterSeriesSpec>({
  name: true,
  points: true,
  color: true,
  shape: true,
});
const BUBBLE_POINT_KEYS = keysOf<BubblePointSpec>({ x: true, y: true, size: true, label: true });
const BUBBLE_SERIES_KEYS = keysOf<BubbleSeriesSpec>({ name: true, points: true, color: true });
const XY_LINE_POINT_KEYS = keysOf<XyLinePointSpec>({ x: true, y: true });
const XY_LINE_SERIES_KEYS = keysOf<XyLineSeriesSpec>({
  name: true,
  points: true,
  color: true,
  lineStyle: true,
  marker: true,
  emphasis: true,
  markerPlacement: true,
});
const PIE_SLICE_KEYS = keysOf<PieSliceSpec>({ label: true, value: true, color: true });
const SANKEY_NODE_KEYS = keysOf<SankeyNodeSpec>({
  id: true,
  label: true,
  color: true,
  value: true,
});
const SANKEY_STAGE_KEYS = keysOf<SankeyStageSpec>({ label: true, nodes: true });
const SANKEY_LINK_KEYS = keysOf<SankeyLinkSpec>({
  source: true,
  target: true,
  value: true,
  color: true,
});
const TREEMAP_ITEM_KEYS = keysOf<TreemapItemSpec>({ label: true, value: true, color: true });
const TREEMAP_GROUP_KEYS = keysOf<TreemapGroupSpec>({ label: true, items: true, color: true });

const CARTESIAN_CHROME_KEY_RECORD: Readonly<Record<keyof CartesianChromeOptions, true>> = {
  valueAxis: true,
  gridlines: true,
  axisSpine: true,
  zeroBaseline: true,
  tickMarks: true,
  tickUnits: true,
};
const HORIZONTAL_CARTESIAN_CHROME_KEY_RECORD: Readonly<
  Record<keyof HorizontalCartesianChromeOptions, true>
> = {
  ...CARTESIAN_CHROME_KEY_RECORD,
  xAxisPosition: true,
};
const XY_CHROME_KEY_RECORD: Readonly<Record<keyof XyChromeOptions, true>> = {
  xAxis: true,
  yAxis: true,
  gridlines: true,
  xSpine: true,
  ySpine: true,
  zeroBaseline: true,
  tickMarks: true,
  xAxisPosition: true,
  tickUnits: true,
};

export const TIMELINE_BARS_KEYS = taggedKeys<TimelineBarsSpec>({
  categories: true,
  values: true,
  style: true,
  forecastStart: true,
  actualColor: true,
  forecastColor: true,
  actualLabel: true,
  forecastLabel: true,
  highlights: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  showValues: true,
  valueLabelPlacement: true,
  valueLabels: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const STACKED_TIMELINE_BARS_KEYS = taggedKeys<StackedTimelineBarsSpec>({
  categories: true,
  series: true,
  forecastStart: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  showTotals: true,
  totalLabels: true,
  segmentLabels: true,
  endLabels: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const GROUPED_BARS_KEYS = taggedKeys<GroupedBarsSpec>({
  categories: true,
  series: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  showValues: true,
  valueLabelPlacement: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const MULTI_SCENARIO_LINES_KEYS = taggedKeys<MultiScenarioLinesSpec>({
  categories: true,
  series: true,
  forecastStart: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  domainMode: true,
  gapMode: true,
  interpolation: true,
  endLabels: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const STACKED_AREA_KEYS = taggedKeys<StackedAreaSpec>({
  categories: true,
  series: true,
  forecastStart: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  fillOpacity: true,
  stackMode: true,
  endLabels: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const VARIANCE_BRIDGE_KEYS = taggedKeys<VarianceBridgeSpec>({
  steps: true,
  totalColor: true,
  positiveColor: true,
  negativeColor: true,
  totalLabel: true,
  positiveLabel: true,
  negativeLabel: true,
  axisLabel: true,
  valueFmt: true,
  yLim: true,
  showValues: true,
  valueLabelPlacement: true,
  categoryTickStep: true,
  legendLoc: true,
  legendNcol: true,
  ...CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const HORIZONTAL_BARS_KEYS = taggedKeys<HorizontalBarsSpec>({
  categories: true,
  values: true,
  style: true,
  colorMode: true,
  highlightIndex: true,
  barColor: true,
  positiveColor: true,
  negativeColor: true,
  highlightColor: true,
  barLabel: true,
  positiveLabel: true,
  negativeLabel: true,
  highlightLabel: true,
  axisLabel: true,
  valueFmt: true,
  xLim: true,
  showValues: true,
  valueLabelPlacement: true,
  valueLabels: true,
  legendLoc: true,
  legendNcol: true,
  ...HORIZONTAL_CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const GROUPED_HORIZONTAL_BARS_KEYS = taggedKeys<GroupedHorizontalBarsSpec>({
  categories: true,
  series: true,
  axisLabel: true,
  valueFmt: true,
  xLim: true,
  showValues: true,
  valueLabelPlacement: true,
  legendLoc: true,
  legendNcol: true,
  ...HORIZONTAL_CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const STACKED_HORIZONTAL_BARS_KEYS = taggedKeys<StackedHorizontalBarsSpec>({
  categories: true,
  series: true,
  axisLabel: true,
  valueFmt: true,
  xLim: true,
  showTotals: true,
  totalLabels: true,
  segmentLabels: true,
  legendLoc: true,
  legendNcol: true,
  ...HORIZONTAL_CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const FOOTBALL_FIELD_KEYS = taggedKeys<FootballFieldSpec>({
  ranges: true,
  style: true,
  colorMode: true,
  barColor: true,
  lowColor: true,
  highColor: true,
  midpointColor: true,
  rangeLabel: true,
  lowLabel: true,
  highLabel: true,
  midpointLabel: true,
  axisLabel: true,
  valueFmt: true,
  xLim: true,
  domainMode: true,
  showValues: true,
  legendLoc: true,
  legendNcol: true,
  ...HORIZONTAL_CARTESIAN_CHROME_KEY_RECORD,
  marks: true,
});
export const SCATTER_KEYS = taggedKeys<ScatterSpec>({
  series: true,
  xAxisLabel: true,
  yAxisLabel: true,
  xValueFmt: true,
  yValueFmt: true,
  xLim: true,
  yLim: true,
  xDomainMode: true,
  yDomainMode: true,
  xScale: true,
  yScale: true,
  legendLoc: true,
  legendNcol: true,
  ...XY_CHROME_KEY_RECORD,
  marks: true,
});
export const BUBBLE_KEYS = taggedKeys<BubbleSpec>({
  series: true,
  xAxisLabel: true,
  yAxisLabel: true,
  xValueFmt: true,
  yValueFmt: true,
  xLim: true,
  yLim: true,
  xDomainMode: true,
  yDomainMode: true,
  xScale: true,
  yScale: true,
  sizeLabel: true,
  sizeFmt: true,
  sizeMax: true,
  sizeLegendLoc: true,
  sizeLegendStyle: true,
  fillOpacity: true,
  legendLoc: true,
  legendNcol: true,
  ...XY_CHROME_KEY_RECORD,
  marks: true,
});
export const XY_LINES_KEYS = taggedKeys<XyLinesSpec>({
  series: true,
  xAxisLabel: true,
  yAxisLabel: true,
  xValueFmt: true,
  yValueFmt: true,
  xLim: true,
  yLim: true,
  xDomainMode: true,
  yDomainMode: true,
  xScale: true,
  yScale: true,
  interpolation: true,
  endLabels: true,
  legendLoc: true,
  legendNcol: true,
  ...XY_CHROME_KEY_RECORD,
  marks: true,
});
export const PIE_KEYS = taggedKeys<PieSpec>({
  slices: true,
  valueFmt: true,
  percentFmt: true,
  sliceLabels: true,
  labelPlacement: true,
  legendLoc: true,
  legendNcol: true,
});
export const DONUT_KEYS = taggedKeys<DonutSpec>({
  slices: true,
  innerRadiusRatio: true,
  centerValue: true,
  centerLabel: true,
  valueFmt: true,
  percentFmt: true,
  sliceLabels: true,
  labelPlacement: true,
  legendLoc: true,
  legendNcol: true,
});
export const SANKEY_KEYS = taggedKeys<SankeySpec>({
  stages: true,
  links: true,
  valueFmt: true,
  percentFmt: true,
  nodeLabels: true,
  linkColorMode: true,
  fillOpacity: true,
});
export const TREEMAP_KEYS = taggedKeys<TreemapSpec>({
  items: true,
  sort: true,
  valueFmt: true,
  percentFmt: true,
  tileLabels: true,
  legendLoc: true,
  legendNcol: true,
});
export const GROUPED_TREEMAP_KEYS = taggedKeys<GroupedTreemapSpec>({
  groups: true,
  tiling: true,
  sort: true,
  valueFmt: true,
  percentFmt: true,
  tileLabels: true,
  tilePercentBase: true,
  groupLabels: true,
  showGroupTotals: true,
  legendLoc: true,
  legendNcol: true,
});

type AxisLimitsNormalizer<TLimits> = (
  limits: TLimits,
  astPath: string,
  seen: Set<object>,
) => AxisLimitsSpec;

function normalizeDenseF64(value: number | undefined, astPath: string): number {
  if (value === undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: expected finite f64 number, got undefined`,
      { astPath },
    );
  }
  return normalizeFiniteF64(value, astPath);
}

export function normalizeAxisLimitsSpec(
  limits: AxisLimitsSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): AxisLimitsSpec {
  return withObjectCycleGuard(limits, astPath, seen, () => {
    assertAllowedKeys(limits, AXIS_LIMITS_KEYS, "axis limits", astPath);
    return {
      min: normalizeFiniteF64(limits.min, joinAstPath(astPath, "min")),
      max: normalizeFiniteF64(limits.max, joinAstPath(astPath, "max")),
    };
  });
}

export function normalizeBandSpan(
  span: BandSpanSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BandSpanSpec {
  assertObjectInput(span, astPath);
  switch (span.type) {
    case "value":
      return withObjectCycleGuard(span, astPath, seen, () => {
        assertAllowedKeys(span, VALUE_BAND_SPAN_KEYS, "value band span", astPath);
        return {
          type: "value",
          start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
          end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
        };
      });
    case "category":
      return withObjectCycleGuard(span, astPath, seen, () => {
        assertAllowedKeys(span, CATEGORY_BAND_SPAN_KEYS, "category band span", astPath);
        return {
          type: "category",
          startIndex: normalizeFiniteNumber(span.startIndex, joinAstPath(astPath, "startIndex")),
          endIndex: normalizeFiniteNumber(span.endIndex, joinAstPath(astPath, "endIndex")),
        };
      });
    default:
      return assertNeverTag(span, astPath);
  }
}

export function normalizeXyBandSpan(
  span: XyBandSpanSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): XyBandSpanSpec {
  assertObjectInput(span, astPath);
  switch (span.type) {
    case "x":
      return withObjectCycleGuard(span, astPath, seen, () => {
        assertAllowedKeys(span, X_BAND_SPAN_KEYS, "x band span", astPath);
        return {
          type: "x",
          start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
          end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
        };
      });
    case "y":
      return withObjectCycleGuard(span, astPath, seen, () => {
        assertAllowedKeys(span, Y_BAND_SPAN_KEYS, "y band span", astPath);
        return {
          type: "y",
          start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
          end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
        };
      });
    default:
      return assertNeverTag(span, astPath);
  }
}

export function normalizeXyChartMark(
  mark: XyChartMarkSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): XyChartMarkSpec {
  assertObjectInput(mark, astPath);
  switch (mark.type) {
    case "referenceLine":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, XY_REFERENCE_LINE_MARK_KEYS, "XY referenceLine mark", astPath);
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
          axis: mark.axis,
          value: normalizeFiniteF64(mark.value, joinAstPath(astPath, "value")),
        };
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.lineStyle !== undefined) out.lineStyle = mark.lineStyle;
        return out;
      });
    case "band":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, XY_BAND_MARK_KEYS, "XY band mark", astPath);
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
          span: normalizeXyBandSpan(mark.span, joinAstPath(astPath, "span"), seen),
        };
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.opacity !== undefined) {
          out.opacity = normalizeFiniteNumber(mark.opacity, joinAstPath(astPath, "opacity"));
        }
        if (mark.edgeStyle !== undefined) out.edgeStyle = mark.edgeStyle;
        return out;
      });
    case "pointMarker":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, XY_POINT_MARKER_MARK_KEYS, "XY pointMarker mark", astPath);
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
          x: normalizeFiniteF64(mark.x, joinAstPath(astPath, "x")),
          y: normalizeFiniteF64(mark.y, joinAstPath(astPath, "y")),
        };
        if (mark.shape !== undefined) out.shape = mark.shape;
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        return out;
      });
    case "callout":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, XY_CALLOUT_MARK_KEYS, "XY callout mark", astPath);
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
          x: normalizeFiniteF64(mark.x, joinAstPath(astPath, "x")),
          y: normalizeFiniteF64(mark.y, joinAstPath(astPath, "y")),
          text: mark.text,
        };
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.style !== undefined) out.style = mark.style;
        if (mark.leaderStyle !== undefined) out.leaderStyle = mark.leaderStyle;
        if (mark.pointer !== undefined) out.pointer = mark.pointer;
        return out;
      });
    default:
      return assertNeverTag(mark, astPath);
  }
}

export function normalizeSparseValuesArray(
  rawValues: readonly (number | null)[],
  astPath: string,
  seen: Set<object>,
): readonly (number | null)[] {
  const valuesPath = joinAstPath(astPath, "values");
  assertArrayInput(rawValues, valuesPath);
  return withCycleGuard(rawValues, valuesPath, seen, () =>
    mapDense(rawValues, (val, idx) =>
      val === null ? null : normalizeDenseF64(val, `${valuesPath}[${idx}]`),
    ),
  );
}

export function normalizeLineOverlayAxis<TLimits>(
  axis:
    | PrimaryLineOverlayAxisSpec
    | (Omit<SecondaryLineOverlayAxisSpec, "yLim"> & { readonly yLim?: TLimits }),
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): LineOverlayAxisSpec {
  return withObjectCycleGuard(axis, astPath, seen, () => {
    switch (axis.type) {
      case "primary":
        assertAllowedKeys(
          axis,
          PRIMARY_LINE_OVERLAY_AXIS_KEYS,
          "primary lineOverlay axis",
          astPath,
        );
        return { type: "primary" };
      case "secondary": {
        assertAllowedKeys(
          axis,
          SECONDARY_LINE_OVERLAY_AXIS_KEYS,
          "secondary lineOverlay axis",
          astPath,
        );
        const out: {
          type: "secondary";
          axisLabel?: string;
          valueFmt?: string;
          yLim?: AxisLimitsSpec;
          domainMode?: ValueDomainMode;
        } = {
          type: "secondary",
        };
        assignChartAxisAndYLim(out, axis, astPath, seen, normalizeYLim);
        if (axis.domainMode !== undefined) out.domainMode = axis.domainMode;
        return out;
      }
      default:
        return assertNeverTag(axis, astPath);
    }
  });
}

export function normalizeLineOverlayFields<TLimits>(
  mark: Omit<LineOverlayMarkSpec, "type" | "axis"> & {
    readonly axis:
      | PrimaryLineOverlayAxisSpec
      | (Omit<SecondaryLineOverlayAxisSpec, "yLim"> & { readonly yLim?: TLimits });
  },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): LineOverlayMarkSpec {
  return withObjectCycleGuard(mark, astPath, seen, () => {
    assertAllowedKeys(
      mark,
      mode === "spec" ? LINE_OVERLAY_KEYS.spec : LINE_OVERLAY_KEYS.options,
      "lineOverlay",
      astPath,
    );
    const values = normalizeSparseValuesArray(mark.values, astPath, seen);
    const axis = normalizeLineOverlayAxis(
      mark.axis,
      joinAstPath(astPath, "axis"),
      seen,
      normalizeYLim,
    );
    const out: {
      type: "lineOverlay";
      values: readonly (number | null)[];
      axis: LineOverlayAxisSpec;
      label?: string;
      color?: string;
      lineStyle?: StrokeStyle;
      interpolation?: LineInterpolation;
      marker?: SeriesMarker;
      emphasis?: SeriesEmphasis;
      markerPlacement?: MarkerPlacement;
      showValues?: boolean;
    } = {
      type: "lineOverlay",
      values,
      axis,
    };
    if (mark.label !== undefined) out.label = mark.label;
    if (mark.color !== undefined) out.color = mark.color;
    if (mark.lineStyle !== undefined) out.lineStyle = mark.lineStyle;
    if (mark.interpolation !== undefined) out.interpolation = mark.interpolation;
    if (mark.marker !== undefined) out.marker = mark.marker;
    if (mark.emphasis !== undefined) out.emphasis = mark.emphasis;
    if (mark.markerPlacement !== undefined) out.markerPlacement = mark.markerPlacement;
    if (mark.showValues !== undefined) out.showValues = mark.showValues;
    return out;
  });
}

export function normalizeChartMark(
  mark: ChartMarkSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ChartMarkSpec {
  assertObjectInput(mark, astPath);
  switch (mark.type) {
    case "referenceLine":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, REFERENCE_LINE_MARK_KEYS, "referenceLine mark", astPath);
        const out: {
          type: "referenceLine";
          value: number;
          label?: string;
          labelPlacement?: MarkLabelPlacement;
          color?: string;
          lineStyle?: StrokeStyle;
        } = {
          type: "referenceLine",
          value: normalizeFiniteF64(mark.value, joinAstPath(astPath, "value")),
        };
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.lineStyle !== undefined) out.lineStyle = mark.lineStyle;
        return out;
      });
    case "categoryLine":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, CATEGORY_LINE_MARK_KEYS, "categoryLine mark", astPath);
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
          categoryIndex: normalizeFiniteNumber(
            mark.categoryIndex,
            joinAstPath(astPath, "categoryIndex"),
          ),
        };
        if (mark.position !== undefined) out.position = mark.position;
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.lineStyle !== undefined) out.lineStyle = mark.lineStyle;
        return out;
      });
    case "band":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, BAND_MARK_KEYS, "band mark", astPath);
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
          span: normalizeBandSpan(mark.span, joinAstPath(astPath, "span"), seen),
        };
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.opacity !== undefined) {
          out.opacity = normalizeFiniteNumber(mark.opacity, joinAstPath(astPath, "opacity"));
        }
        if (mark.edgeStyle !== undefined) out.edgeStyle = mark.edgeStyle;
        return out;
      });
    case "pointMarker":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, POINT_MARKER_MARK_KEYS, "pointMarker mark", astPath);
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
          categoryIndex: normalizeFiniteNumber(
            mark.categoryIndex,
            joinAstPath(astPath, "categoryIndex"),
          ),
          value: normalizeFiniteF64(mark.value, joinAstPath(astPath, "value")),
        };
        if (mark.shape !== undefined) out.shape = mark.shape;
        if (mark.label !== undefined) out.label = mark.label;
        if (mark.labelPlacement !== undefined) out.labelPlacement = mark.labelPlacement;
        if (mark.color !== undefined) out.color = mark.color;
        return out;
      });
    case "callout":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, CALLOUT_MARK_KEYS, "callout mark", astPath);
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
          categoryIndex: normalizeFiniteNumber(
            mark.categoryIndex,
            joinAstPath(astPath, "categoryIndex"),
          ),
          value: normalizeFiniteF64(mark.value, joinAstPath(astPath, "value")),
          text: mark.text,
        };
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.style !== undefined) out.style = mark.style;
        if (mark.leaderStyle !== undefined) out.leaderStyle = mark.leaderStyle;
        if (mark.pointer !== undefined) out.pointer = mark.pointer;
        return out;
      });
    case "growthArrow":
      return withObjectCycleGuard(mark, astPath, seen, () => {
        assertAllowedKeys(mark, GROWTH_ARROW_MARK_KEYS, "growthArrow mark", astPath);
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
          startIndex: normalizeFiniteNumber(mark.startIndex, joinAstPath(astPath, "startIndex")),
          endIndex: normalizeFiniteNumber(mark.endIndex, joinAstPath(astPath, "endIndex")),
          startValue: normalizeFiniteF64(mark.startValue, joinAstPath(astPath, "startValue")),
          endValue: normalizeFiniteF64(mark.endValue, joinAstPath(astPath, "endValue")),
          label: mark.label,
        };
        if (mark.startSeriesIndex !== undefined) {
          out.startSeriesIndex = normalizeFiniteNumber(
            mark.startSeriesIndex,
            joinAstPath(astPath, "startSeriesIndex"),
          );
        }
        if (mark.endSeriesIndex !== undefined) {
          out.endSeriesIndex = normalizeFiniteNumber(
            mark.endSeriesIndex,
            joinAstPath(astPath, "endSeriesIndex"),
          );
        }
        if (mark.color !== undefined) out.color = mark.color;
        if (mark.style !== undefined) out.style = mark.style;
        return out;
      });
    case "lineOverlay":
      return normalizeLineOverlayFields(mark, astPath, seen, normalizeAxisLimitsSpec, "spec");
    default:
      return assertNeverTag(mark, astPath);
  }
}

function normalizeDenseValuesArray(
  rawValues: readonly number[],
  astPath: string,
  seen: Set<object>,
): readonly number[] {
  const valuesPath = joinAstPath(astPath, "values");
  assertArrayInput(rawValues, valuesPath);
  return withCycleGuard(rawValues, valuesPath, seen, () =>
    mapDense(rawValues, (val, idx) => normalizeDenseF64(val, `${valuesPath}[${idx}]`)),
  );
}

function normalizeOptionalSparseLabelsArray(
  rawLabels: readonly (string | null)[] | undefined,
  fieldPath: string,
  seen: Set<object>,
): readonly (string | null)[] | undefined {
  if (rawLabels === undefined) return undefined;
  assertArrayInput(rawLabels, fieldPath);
  return withCycleGuard(rawLabels, fieldPath, seen, () => {
    const out: (string | null)[] = [];
    for (let idx = 0; idx < rawLabels.length; idx += 1) {
      const entryPath = `${fieldPath}[${idx}]`;
      if (!(idx in rawLabels)) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid value at \`${entryPath}\`: sparse array hole is not allowed`,
          { astPath: entryPath },
        );
      }
      const entry: unknown = rawLabels[idx];
      if (entry !== null && typeof entry !== "string") {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid value at \`${entryPath}\`: expected string or null`,
          { astPath: entryPath },
        );
      }
      out.push(entry);
    }
    return out;
  });
}

export function normalizeAreaSeries(
  series: AreaSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): AreaSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, AREA_SERIES_KEYS, "area series", astPath);
    const values = normalizeDenseValuesArray(series.values, astPath, seen);
    const out: {
      name: string;
      values: readonly number[];
      color?: string;
    } = {
      name: series.name,
      values,
    };
    if (series.color !== undefined) out.color = series.color;
    return out;
  });
}

export function normalizeBarSeries(
  series: BarSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BarSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, BAR_SERIES_KEYS, "bar series", astPath);
    const values = normalizeDenseValuesArray(series.values, astPath, seen);
    const valueLabels = normalizeOptionalSparseLabelsArray(
      series.valueLabels,
      joinAstPath(astPath, "valueLabels"),
      seen,
    );
    const out: {
      name: string;
      values: readonly number[];
      color?: string;
      valueLabels?: readonly (string | null)[];
    } = {
      name: series.name,
      values,
    };
    if (series.color !== undefined) out.color = series.color;
    if (valueLabels !== undefined) out.valueLabels = valueLabels;
    return out;
  });
}

export function normalizeBarHighlight(
  highlight: BarHighlightSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BarHighlightSpec {
  return withObjectCycleGuard(highlight, astPath, seen, () => {
    assertAllowedKeys(highlight, BAR_HIGHLIGHT_KEYS, "bar highlight", astPath);
    const indicesPath = joinAstPath(astPath, "indices");
    assertArrayInput(highlight.indices, indicesPath);
    const indices = withCycleGuard(highlight.indices, indicesPath, seen, () =>
      mapDense(highlight.indices, (idx, i) => {
        const entryPath = `${indicesPath}[${i}]`;
        if (idx === undefined) {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${entryPath}\`: expected finite number, got undefined`,
            { astPath: entryPath },
          );
        }
        return normalizeFiniteNumber(idx, entryPath);
      }),
    );
    const out: {
      indices: readonly number[];
      color: string;
      label?: string;
    } = {
      indices,
      color: highlight.color,
    };
    if (highlight.label !== undefined) out.label = highlight.label;
    return out;
  });
}

export function normalizeLineSeries(
  series: LineSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): LineSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, LINE_SERIES_KEYS, "line series", astPath);
    const values = normalizeSparseValuesArray(series.values, astPath, seen);
    const out: {
      name: string;
      values: readonly (number | null)[];
      color?: string;
      lineStyle?: StrokeStyle;
      marker?: SeriesMarker;
      emphasis?: SeriesEmphasis;
      markerPlacement?: MarkerPlacement;
    } = {
      name: series.name,
      values,
    };
    if (series.color !== undefined) out.color = series.color;
    if (series.lineStyle !== undefined) out.lineStyle = series.lineStyle;
    if (series.marker !== undefined) out.marker = series.marker;
    if (series.emphasis !== undefined) out.emphasis = series.emphasis;
    if (series.markerPlacement !== undefined) out.markerPlacement = series.markerPlacement;
    return out;
  });
}

function normalizeDenseObjectArray<T>(
  items: readonly T[],
  arrayPath: string,
  seen: Set<object>,
  normalizeItem: (item: T, itemPath: string, seen: Set<object>) => T,
): readonly T[] {
  assertArrayInput(items, arrayPath);
  return withCycleGuard(items, arrayPath, seen, () =>
    mapDense(items, (entry, idx) => {
      const entryPath = `${arrayPath}[${idx}]`;
      if (entry === undefined) {
        throw new F10Error("INVALID_VALUE", `invalid value at \`${entryPath}\`: expected object`, {
          astPath: entryPath,
        });
      }
      return normalizeItem(entry, entryPath, seen);
    }),
  );
}

function normalizeCategoriesArray(
  categories: readonly string[],
  astPath: string,
  seen: Set<object>,
): readonly string[] {
  const categoriesPath = joinAstPath(astPath, "categories");
  assertArrayInput(categories, categoriesPath);
  return withCycleGuard(categories, categoriesPath, seen, () => {
    const out: string[] = [];
    for (let idx = 0; idx < categories.length; idx += 1) {
      const entryPath = `${categoriesPath}[${idx}]`;
      if (!Object.hasOwn(categories, idx)) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid value at \`${entryPath}\`: sparse array holes are not allowed`,
          { astPath: entryPath },
        );
      }
      const entry: unknown = categories[idx];
      if (entry === undefined) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid value at \`${entryPath}\`: undefined array elements are not allowed`,
          { astPath: entryPath },
        );
      }
      if (typeof entry !== "string") {
        throw new F10Error("INVALID_VALUE", `invalid value at \`${entryPath}\`: expected string`, {
          astPath: entryPath,
        });
      }
      out.push(entry);
    }
    return out;
  });
}

function assignChartAxisAndYLim<TLimits>(
  out: { axisLabel?: string; valueFmt?: string; yLim?: AxisLimitsSpec },
  spec: {
    readonly axisLabel?: string;
    readonly valueFmt?: string;
    readonly yLim?: TLimits;
  },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): void {
  if (spec.axisLabel !== undefined) out.axisLabel = spec.axisLabel;
  if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
  if (spec.yLim !== undefined) {
    out.yLim = normalizeYLim(spec.yLim, joinAstPath(astPath, "yLim"), seen);
  }
}

function assignChartAxisAndXLim<TLimits>(
  out: { axisLabel?: string; valueFmt?: string; xLim?: AxisLimitsSpec },
  spec: {
    readonly axisLabel?: string;
    readonly valueFmt?: string;
    readonly xLim?: TLimits;
  },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
): void {
  if (spec.axisLabel !== undefined) out.axisLabel = spec.axisLabel;
  if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
  if (spec.xLim !== undefined) {
    out.xLim = normalizeXLim(spec.xLim, joinAstPath(astPath, "xLim"), seen);
  }
}

function assignLegend(
  out: {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
  },
  spec: {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
  },
  astPath: string,
): void {
  if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
  if (spec.legendNcol !== undefined) {
    out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
  }
}

function assignMarks<TMark>(
  out: {
    marks?: readonly TMark[];
  },
  spec: {
    readonly marks?: readonly TMark[];
  },
  astPath: string,
  seen: Set<object>,
  normalizeMark: (mark: TMark, markPath: string, seen: Set<object>) => TMark,
): void {
  if (spec.marks !== undefined) {
    const marks = normalizeDenseObjectArray(
      spec.marks,
      joinAstPath(astPath, "marks"),
      seen,
      normalizeMark,
    );
    if (marks.length > 0) {
      out.marks = marks;
    }
  }
}

function assignCategoryTickStep(
  out: { categoryTickStep?: number },
  spec: { readonly categoryTickStep?: number },
  astPath: string,
): void {
  if (spec.categoryTickStep !== undefined) {
    out.categoryTickStep = normalizeFiniteNumber(
      spec.categoryTickStep,
      joinAstPath(astPath, "categoryTickStep"),
    );
  }
}

function assignCartesianLegendChromeAndMarks(
  out: MutableCartesianChrome & {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
    marks?: readonly ChartMarkSpec[];
  },
  spec: CartesianChromeOptions & {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
    readonly marks?: readonly ChartMarkSpec[];
  },
  astPath: string,
  seen: Set<object>,
): void {
  assignLegend(out, spec, astPath);
  assignCartesianChrome(out, spec);
  assignMarks(out, spec, astPath, seen, normalizeChartMark);
}

function assignHorizontalCartesianLegendChromeAndMarks(
  out: MutableHorizontalCartesianChrome & {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
    marks?: readonly ChartMarkSpec[];
  },
  spec: HorizontalCartesianChromeOptions & {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
    readonly marks?: readonly ChartMarkSpec[];
  },
  astPath: string,
  seen: Set<object>,
): void {
  assignLegend(out, spec, astPath);
  assignHorizontalCartesianChrome(out, spec);
  assignMarks(out, spec, astPath, seen, normalizeChartMark);
}

function assignXyLegendChromeAndMarks(
  out: MutableXyChrome & {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
    marks?: readonly XyChartMarkSpec[];
  },
  spec: XyChromeOptions & {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
    readonly marks?: readonly XyChartMarkSpec[];
  },
  astPath: string,
  seen: Set<object>,
): void {
  assignLegend(out, spec, astPath);
  assignXyChrome(out, spec);
  assignMarks(out, spec, astPath, seen, normalizeXyChartMark);
}

function assignXyChartAxes<TLimits>(
  out: {
    xAxisLabel?: string;
    yAxisLabel?: string;
    xValueFmt?: string;
    yValueFmt?: string;
    xLim?: AxisLimitsSpec;
    yLim?: AxisLimitsSpec;
    xDomainMode?: ValueDomainMode;
    yDomainMode?: ValueDomainMode;
    xScale?: NumericScaleKind;
    yScale?: NumericScaleKind;
  },
  spec: {
    readonly xAxisLabel?: string;
    readonly yAxisLabel?: string;
    readonly xValueFmt?: string;
    readonly yValueFmt?: string;
    readonly xLim?: TLimits;
    readonly yLim?: TLimits;
    readonly xDomainMode?: ValueDomainMode;
    readonly yDomainMode?: ValueDomainMode;
    readonly xScale?: NumericScaleKind;
    readonly yScale?: NumericScaleKind;
  },
  astPath: string,
  seen: Set<object>,
  normalizeLimits: AxisLimitsNormalizer<TLimits>,
): void {
  if (spec.xAxisLabel !== undefined) out.xAxisLabel = spec.xAxisLabel;
  if (spec.yAxisLabel !== undefined) out.yAxisLabel = spec.yAxisLabel;
  if (spec.xValueFmt !== undefined) out.xValueFmt = spec.xValueFmt;
  if (spec.yValueFmt !== undefined) out.yValueFmt = spec.yValueFmt;
  if (spec.xLim !== undefined) {
    out.xLim = normalizeLimits(spec.xLim, joinAstPath(astPath, "xLim"), seen);
  }
  if (spec.yLim !== undefined) {
    out.yLim = normalizeLimits(spec.yLim, joinAstPath(astPath, "yLim"), seen);
  }
  if (spec.xDomainMode !== undefined) out.xDomainMode = spec.xDomainMode;
  if (spec.yDomainMode !== undefined) out.yDomainMode = spec.yDomainMode;
  if (spec.xScale !== undefined) out.xScale = spec.xScale;
  if (spec.yScale !== undefined) out.yScale = spec.yScale;
}

interface MutableCartesianChrome {
  valueAxis?: ChartVisibility;
  gridlines?: ChartVisibility;
  axisSpine?: ChartVisibility;
  zeroBaseline?: ChartVisibility;
  tickMarks?: ChartVisibility;
  tickUnits?: TickUnitMode;
}

interface MutableHorizontalCartesianChrome extends MutableCartesianChrome {
  xAxisPosition?: XAxisPosition;
}

interface MutableXyChrome {
  xAxis?: ChartVisibility;
  yAxis?: ChartVisibility;
  gridlines?: XyGridlinesMode;
  xSpine?: ChartVisibility;
  ySpine?: ChartVisibility;
  zeroBaseline?: XyZeroBaselineMode;
  tickMarks?: XyTickMarksMode;
  xAxisPosition?: XAxisPosition;
  tickUnits?: TickUnitMode;
}

function assignCartesianChrome(out: MutableCartesianChrome, spec: CartesianChromeOptions): void {
  if (spec.valueAxis !== undefined) out.valueAxis = spec.valueAxis;
  if (spec.gridlines !== undefined) out.gridlines = spec.gridlines;
  if (spec.axisSpine !== undefined) out.axisSpine = spec.axisSpine;
  if (spec.zeroBaseline !== undefined) out.zeroBaseline = spec.zeroBaseline;
  if (spec.tickMarks !== undefined) out.tickMarks = spec.tickMarks;
  if (spec.tickUnits !== undefined) out.tickUnits = spec.tickUnits;
}

function assignHorizontalCartesianChrome(
  out: MutableHorizontalCartesianChrome,
  spec: HorizontalCartesianChromeOptions,
): void {
  if (spec.valueAxis !== undefined) out.valueAxis = spec.valueAxis;
  if (spec.gridlines !== undefined) out.gridlines = spec.gridlines;
  if (spec.axisSpine !== undefined) out.axisSpine = spec.axisSpine;
  if (spec.zeroBaseline !== undefined) out.zeroBaseline = spec.zeroBaseline;
  if (spec.tickMarks !== undefined) out.tickMarks = spec.tickMarks;
  if (spec.xAxisPosition !== undefined) out.xAxisPosition = spec.xAxisPosition;
  if (spec.tickUnits !== undefined) out.tickUnits = spec.tickUnits;
}

function assignXyChrome(out: MutableXyChrome, spec: XyChromeOptions): void {
  if (spec.xAxis !== undefined) out.xAxis = spec.xAxis;
  if (spec.yAxis !== undefined) out.yAxis = spec.yAxis;
  if (spec.gridlines !== undefined) out.gridlines = spec.gridlines;
  if (spec.xSpine !== undefined) out.xSpine = spec.xSpine;
  if (spec.ySpine !== undefined) out.ySpine = spec.ySpine;
  if (spec.zeroBaseline !== undefined) out.zeroBaseline = spec.zeroBaseline;
  if (spec.tickMarks !== undefined) out.tickMarks = spec.tickMarks;
  if (spec.xAxisPosition !== undefined) out.xAxisPosition = spec.xAxisPosition;
  if (spec.tickUnits !== undefined) out.tickUnits = spec.tickUnits;
}

export function normalizeTimelineBarsFields<TLimits>(
  spec: Omit<TimelineBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): TimelineBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? TIMELINE_BARS_KEYS.spec : TIMELINE_BARS_KEYS.options,
      "timelineBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const values = normalizeDenseValuesArray(spec.values, astPath, seen);

    const out: MutableCartesianChrome & {
      type: "timelineBars";
      categories: readonly string[];
      values: readonly number[];
      style?: BarStyle;
      forecastStart?: number;
      actualColor?: string;
      forecastColor?: string;
      actualLabel?: string;
      forecastLabel?: string;
      highlights?: readonly BarHighlightSpec[];
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showValues?: boolean;
      valueLabelPlacement?: ValueLabelPlacement;
      valueLabels?: readonly (string | null)[];
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "timelineBars",
      categories,
      values,
    };

    if (spec.style !== undefined) out.style = spec.style;
    if (spec.forecastStart !== undefined) {
      out.forecastStart = normalizeFiniteNumber(
        spec.forecastStart,
        joinAstPath(astPath, "forecastStart"),
      );
    }
    if (spec.actualColor !== undefined) out.actualColor = spec.actualColor;
    if (spec.forecastColor !== undefined) out.forecastColor = spec.forecastColor;
    if (spec.actualLabel !== undefined) out.actualLabel = spec.actualLabel;
    if (spec.forecastLabel !== undefined) out.forecastLabel = spec.forecastLabel;
    if (spec.highlights !== undefined) {
      const highlights = normalizeDenseObjectArray(
        spec.highlights,
        joinAstPath(astPath, "highlights"),
        seen,
        normalizeBarHighlight,
      );
      if (highlights.length > 0) {
        out.highlights = highlights;
      }
    }
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    if (spec.valueLabelPlacement !== undefined) out.valueLabelPlacement = spec.valueLabelPlacement;
    const valueLabels = normalizeOptionalSparseLabelsArray(
      spec.valueLabels,
      joinAstPath(astPath, "valueLabels"),
      seen,
    );
    if (valueLabels !== undefined) out.valueLabels = valueLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeTimelineBarsSpec(
  spec: Omit<TimelineBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): TimelineBarsSpec {
  return normalizeTimelineBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeStackedTimelineBarsFields<TLimits>(
  spec: Omit<StackedTimelineBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): StackedTimelineBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? STACKED_TIMELINE_BARS_KEYS.spec : STACKED_TIMELINE_BARS_KEYS.options,
      "stackedTimelineBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: MutableCartesianChrome & {
      type: "stackedTimelineBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      forecastStart?: number;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showTotals?: boolean;
      totalLabels?: readonly (string | null)[];
      segmentLabels?: SegmentLabelMode;
      endLabels?: EndLabelMode;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "stackedTimelineBars",
      categories,
      series,
    };

    if (spec.forecastStart !== undefined) {
      out.forecastStart = normalizeFiniteNumber(
        spec.forecastStart,
        joinAstPath(astPath, "forecastStart"),
      );
    }
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.showTotals !== undefined) out.showTotals = spec.showTotals;
    const totalLabels = normalizeOptionalSparseLabelsArray(
      spec.totalLabels,
      joinAstPath(astPath, "totalLabels"),
      seen,
    );
    if (totalLabels !== undefined) out.totalLabels = totalLabels;
    if (spec.segmentLabels !== undefined) out.segmentLabels = spec.segmentLabels;
    if (spec.endLabels !== undefined) out.endLabels = spec.endLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedTimelineBarsSpec(
  spec: Omit<StackedTimelineBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): StackedTimelineBarsSpec {
  return normalizeStackedTimelineBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeGroupedBarsFields<TLimits>(
  spec: Omit<GroupedBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): GroupedBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? GROUPED_BARS_KEYS.spec : GROUPED_BARS_KEYS.options,
      "groupedBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: MutableCartesianChrome & {
      type: "groupedBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showValues?: boolean;
      valueLabelPlacement?: ValueLabelPlacement;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "groupedBars",
      categories,
      series,
    };

    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    if (spec.valueLabelPlacement !== undefined) out.valueLabelPlacement = spec.valueLabelPlacement;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeGroupedBarsSpec(
  spec: Omit<GroupedBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): GroupedBarsSpec {
  return normalizeGroupedBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeMultiScenarioLinesFields<TLimits>(
  spec: Omit<MultiScenarioLinesSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): MultiScenarioLinesSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? MULTI_SCENARIO_LINES_KEYS.spec : MULTI_SCENARIO_LINES_KEYS.options,
      "multiScenarioLines",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeLineSeries,
    );

    const out: MutableCartesianChrome & {
      type: "multiScenarioLines";
      categories: readonly string[];
      series: readonly LineSeriesSpec[];
      forecastStart?: number;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      domainMode?: ValueDomainMode;
      gapMode?: LineGapMode;
      interpolation?: LineInterpolation;
      endLabels?: EndLabelMode;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "multiScenarioLines",
      categories,
      series,
    };

    if (spec.forecastStart !== undefined) {
      out.forecastStart = normalizeFiniteNumber(
        spec.forecastStart,
        joinAstPath(astPath, "forecastStart"),
      );
    }
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.domainMode !== undefined) out.domainMode = spec.domainMode;
    if (spec.gapMode !== undefined) out.gapMode = spec.gapMode;
    if (spec.interpolation !== undefined) out.interpolation = spec.interpolation;
    if (spec.endLabels !== undefined) out.endLabels = spec.endLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeMultiScenarioLinesSpec(
  spec: Omit<MultiScenarioLinesSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): MultiScenarioLinesSpec {
  return normalizeMultiScenarioLinesFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeStackedAreaFields<TLimits>(
  spec: Omit<StackedAreaSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): StackedAreaSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? STACKED_AREA_KEYS.spec : STACKED_AREA_KEYS.options,
      "stackedArea",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeAreaSeries,
    );

    const out: MutableCartesianChrome & {
      type: "stackedArea";
      categories: readonly string[];
      series: readonly AreaSeriesSpec[];
      forecastStart?: number;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      fillOpacity?: number;
      stackMode?: StackMode;
      endLabels?: EndLabelMode;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "stackedArea",
      categories,
      series,
    };

    if (spec.forecastStart !== undefined) {
      out.forecastStart = normalizeFiniteNumber(
        spec.forecastStart,
        joinAstPath(astPath, "forecastStart"),
      );
    }
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.fillOpacity !== undefined) {
      out.fillOpacity = normalizeFiniteNumber(
        spec.fillOpacity,
        joinAstPath(astPath, "fillOpacity"),
      );
    }
    if (spec.stackMode !== undefined) out.stackMode = spec.stackMode;
    if (spec.endLabels !== undefined) out.endLabels = spec.endLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedAreaSpec(
  spec: Omit<StackedAreaSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): StackedAreaSpec {
  return normalizeStackedAreaFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeVarianceBridgeStep(
  step: VarianceBridgeStepSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): VarianceBridgeStepSpec {
  return withObjectCycleGuard(step, astPath, seen, () => {
    assertAllowedKeys(step, VARIANCE_BRIDGE_STEP_KEYS, "varianceBridge step", astPath);
    const out: {
      label: string;
      kind: VarianceBridgeStepSpec["kind"];
      value: number;
      color?: string;
      valueLabel?: string;
    } = {
      label: step.label,
      kind: step.kind,
      value: normalizeDenseF64(step.value, joinAstPath(astPath, "value")),
    };
    if (step.color !== undefined) out.color = step.color;
    if (step.valueLabel !== undefined) out.valueLabel = step.valueLabel;
    return out;
  });
}

export function normalizeVarianceBridgeFields<TLimits>(
  spec: Omit<VarianceBridgeSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): VarianceBridgeSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? VARIANCE_BRIDGE_KEYS.spec : VARIANCE_BRIDGE_KEYS.options,
      "varianceBridge",
      astPath,
    );
    const steps = normalizeDenseObjectArray(
      spec.steps,
      joinAstPath(astPath, "steps"),
      seen,
      normalizeVarianceBridgeStep,
    );

    const out: MutableCartesianChrome & {
      type: "varianceBridge";
      steps: readonly VarianceBridgeStepSpec[];
      totalColor?: string;
      positiveColor?: string;
      negativeColor?: string;
      totalLabel?: string;
      positiveLabel?: string;
      negativeLabel?: string;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showValues?: boolean;
      valueLabelPlacement?: ValueLabelPlacement;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "varianceBridge",
      steps,
    };

    if (spec.totalColor !== undefined) out.totalColor = spec.totalColor;
    if (spec.positiveColor !== undefined) out.positiveColor = spec.positiveColor;
    if (spec.negativeColor !== undefined) out.negativeColor = spec.negativeColor;
    if (spec.totalLabel !== undefined) out.totalLabel = spec.totalLabel;
    if (spec.positiveLabel !== undefined) out.positiveLabel = spec.positiveLabel;
    if (spec.negativeLabel !== undefined) out.negativeLabel = spec.negativeLabel;
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    if (spec.valueLabelPlacement !== undefined) out.valueLabelPlacement = spec.valueLabelPlacement;
    assignCategoryTickStep(out, spec, astPath);
    assignCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeVarianceBridgeSpec(
  spec: Omit<VarianceBridgeSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): VarianceBridgeSpec {
  return normalizeVarianceBridgeFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeHorizontalBarsFields<TLimits>(
  spec: Omit<HorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): HorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? HORIZONTAL_BARS_KEYS.spec : HORIZONTAL_BARS_KEYS.options,
      "horizontalBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const values = normalizeDenseValuesArray(spec.values, astPath, seen);

    const out: MutableHorizontalCartesianChrome & {
      type: "horizontalBars";
      categories: readonly string[];
      values: readonly number[];
      style?: BarStyle;
      colorMode?: BarColorMode;
      highlightIndex?: number;
      barColor?: string;
      positiveColor?: string;
      negativeColor?: string;
      highlightColor?: string;
      barLabel?: string;
      positiveLabel?: string;
      negativeLabel?: string;
      highlightLabel?: string;
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      showValues?: boolean;
      valueLabelPlacement?: ValueLabelPlacement;
      valueLabels?: readonly (string | null)[];
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "horizontalBars",
      categories,
      values,
    };

    if (spec.style !== undefined) out.style = spec.style;
    if (spec.colorMode !== undefined) out.colorMode = spec.colorMode;
    if (spec.highlightIndex !== undefined) {
      out.highlightIndex = normalizeFiniteNumber(
        spec.highlightIndex,
        joinAstPath(astPath, "highlightIndex"),
      );
    }
    if (spec.barColor !== undefined) out.barColor = spec.barColor;
    if (spec.positiveColor !== undefined) out.positiveColor = spec.positiveColor;
    if (spec.negativeColor !== undefined) out.negativeColor = spec.negativeColor;
    if (spec.highlightColor !== undefined) out.highlightColor = spec.highlightColor;
    if (spec.barLabel !== undefined) out.barLabel = spec.barLabel;
    if (spec.positiveLabel !== undefined) out.positiveLabel = spec.positiveLabel;
    if (spec.negativeLabel !== undefined) out.negativeLabel = spec.negativeLabel;
    if (spec.highlightLabel !== undefined) out.highlightLabel = spec.highlightLabel;
    assignChartAxisAndXLim(out, spec, astPath, seen, normalizeXLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    if (spec.valueLabelPlacement !== undefined) out.valueLabelPlacement = spec.valueLabelPlacement;
    const valueLabels = normalizeOptionalSparseLabelsArray(
      spec.valueLabels,
      joinAstPath(astPath, "valueLabels"),
      seen,
    );
    if (valueLabels !== undefined) out.valueLabels = valueLabels;
    assignHorizontalCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeHorizontalBarsSpec(
  spec: Omit<HorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): HorizontalBarsSpec {
  return normalizeHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeGroupedHorizontalBarsFields<TLimits>(
  spec: Omit<GroupedHorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): GroupedHorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? GROUPED_HORIZONTAL_BARS_KEYS.spec : GROUPED_HORIZONTAL_BARS_KEYS.options,
      "groupedHorizontalBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: MutableHorizontalCartesianChrome & {
      type: "groupedHorizontalBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      showValues?: boolean;
      valueLabelPlacement?: ValueLabelPlacement;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "groupedHorizontalBars",
      categories,
      series,
    };

    assignChartAxisAndXLim(out, spec, astPath, seen, normalizeXLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    if (spec.valueLabelPlacement !== undefined) out.valueLabelPlacement = spec.valueLabelPlacement;
    assignHorizontalCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeGroupedHorizontalBarsSpec(
  spec: Omit<GroupedHorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): GroupedHorizontalBarsSpec {
  return normalizeGroupedHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeStackedHorizontalBarsFields<TLimits>(
  spec: Omit<StackedHorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): StackedHorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? STACKED_HORIZONTAL_BARS_KEYS.spec : STACKED_HORIZONTAL_BARS_KEYS.options,
      "stackedHorizontalBars",
      astPath,
    );
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: MutableHorizontalCartesianChrome & {
      type: "stackedHorizontalBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      showTotals?: boolean;
      totalLabels?: readonly (string | null)[];
      segmentLabels?: SegmentLabelMode;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "stackedHorizontalBars",
      categories,
      series,
    };

    assignChartAxisAndXLim(out, spec, astPath, seen, normalizeXLim);
    if (spec.showTotals !== undefined) out.showTotals = spec.showTotals;
    const totalLabels = normalizeOptionalSparseLabelsArray(
      spec.totalLabels,
      joinAstPath(astPath, "totalLabels"),
      seen,
    );
    if (totalLabels !== undefined) out.totalLabels = totalLabels;
    if (spec.segmentLabels !== undefined) out.segmentLabels = spec.segmentLabels;
    assignHorizontalCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedHorizontalBarsSpec(
  spec: Omit<StackedHorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): StackedHorizontalBarsSpec {
  return normalizeStackedHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeFootballFieldRange(
  range: FootballFieldRangeSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): FootballFieldRangeSpec {
  return withObjectCycleGuard(range, astPath, seen, () => {
    assertAllowedKeys(range, FOOTBALL_FIELD_RANGE_KEYS, "footballField range", astPath);
    const out: {
      label: string;
      low: number;
      high: number;
      midpoint?: number;
      color?: string;
      lowColor?: string;
      highColor?: string;
    } = {
      label: range.label,
      low: normalizeDenseF64(range.low, joinAstPath(astPath, "low")),
      high: normalizeDenseF64(range.high, joinAstPath(astPath, "high")),
    };
    if (range.midpoint !== undefined) {
      out.midpoint = normalizeFiniteF64(range.midpoint, joinAstPath(astPath, "midpoint"));
    }
    if (range.color !== undefined) out.color = range.color;
    if (range.lowColor !== undefined) out.lowColor = range.lowColor;
    if (range.highColor !== undefined) out.highColor = range.highColor;
    return out;
  });
}

export function normalizeFootballFieldFields<TLimits>(
  spec: Omit<FootballFieldSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): FootballFieldSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? FOOTBALL_FIELD_KEYS.spec : FOOTBALL_FIELD_KEYS.options,
      "footballField",
      astPath,
    );
    const ranges = normalizeDenseObjectArray(
      spec.ranges,
      joinAstPath(astPath, "ranges"),
      seen,
      normalizeFootballFieldRange,
    );

    const out: MutableHorizontalCartesianChrome & {
      type: "footballField";
      ranges: readonly FootballFieldRangeSpec[];
      style?: FootballFieldStyle;
      colorMode?: FootballFieldColorMode;
      barColor?: string;
      lowColor?: string;
      highColor?: string;
      midpointColor?: string;
      rangeLabel?: string;
      lowLabel?: string;
      highLabel?: string;
      midpointLabel?: string;
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      domainMode?: ValueDomainMode;
      showValues?: boolean;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "footballField",
      ranges,
    };

    if (spec.style !== undefined) out.style = spec.style;
    if (spec.colorMode !== undefined) out.colorMode = spec.colorMode;
    if (spec.barColor !== undefined) out.barColor = spec.barColor;
    if (spec.lowColor !== undefined) out.lowColor = spec.lowColor;
    if (spec.highColor !== undefined) out.highColor = spec.highColor;
    if (spec.midpointColor !== undefined) out.midpointColor = spec.midpointColor;
    if (spec.rangeLabel !== undefined) out.rangeLabel = spec.rangeLabel;
    if (spec.lowLabel !== undefined) out.lowLabel = spec.lowLabel;
    if (spec.highLabel !== undefined) out.highLabel = spec.highLabel;
    if (spec.midpointLabel !== undefined) out.midpointLabel = spec.midpointLabel;
    assignChartAxisAndXLim(out, spec, astPath, seen, normalizeXLim);
    if (spec.domainMode !== undefined) out.domainMode = spec.domainMode;
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    assignHorizontalCartesianLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeFootballFieldSpec(
  spec: Omit<FootballFieldSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): FootballFieldSpec {
  return normalizeFootballFieldFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeScatterPoint(
  point: ScatterPointSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ScatterPointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
    assertAllowedKeys(point, SCATTER_POINT_KEYS, "scatter point", astPath);
    const out: {
      x: number;
      y: number;
      label?: string;
    } = {
      x: normalizeDenseF64(point.x, joinAstPath(astPath, "x")),
      y: normalizeDenseF64(point.y, joinAstPath(astPath, "y")),
    };
    if (point.label !== undefined) out.label = point.label;
    return out;
  });
}

export function normalizeScatterSeries(
  series: ScatterSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ScatterSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, SCATTER_SERIES_KEYS, "scatter series", astPath);
    const points = normalizeDenseObjectArray(
      series.points,
      joinAstPath(astPath, "points"),
      seen,
      normalizeScatterPoint,
    );
    const out: {
      name: string;
      points: readonly ScatterPointSpec[];
      color?: string;
      shape?: ChartMarkerShape;
    } = {
      name: series.name,
      points,
    };
    if (series.color !== undefined) out.color = series.color;
    if (series.shape !== undefined) out.shape = series.shape;
    return out;
  });
}

export function normalizeScatterFields<TLimits>(
  spec: Omit<ScatterSpec, "type" | "xLim" | "yLim"> & {
    readonly xLim?: TLimits;
    readonly yLim?: TLimits;
  },
  astPath: string,
  seen: Set<object>,
  normalizeLimits: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): ScatterSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? SCATTER_KEYS.spec : SCATTER_KEYS.options,
      "scatter",
      astPath,
    );
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeScatterSeries,
    );
    const out: MutableXyChrome & {
      type: "scatter";
      series: readonly ScatterSeriesSpec[];
      xAxisLabel?: string;
      yAxisLabel?: string;
      xValueFmt?: string;
      yValueFmt?: string;
      xLim?: AxisLimitsSpec;
      yLim?: AxisLimitsSpec;
      xDomainMode?: ValueDomainMode;
      yDomainMode?: ValueDomainMode;
      xScale?: NumericScaleKind;
      yScale?: NumericScaleKind;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly XyChartMarkSpec[];
    } = {
      type: "scatter",
      series,
    };

    assignXyChartAxes(out, spec, astPath, seen, normalizeLimits);
    assignXyLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeScatterSpec(
  spec: Omit<ScatterSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): ScatterSpec {
  return normalizeScatterFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeBubblePoint(
  point: BubblePointSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BubblePointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
    assertAllowedKeys(point, BUBBLE_POINT_KEYS, "bubble point", astPath);
    const out: {
      x: number;
      y: number;
      size: number;
      label?: string;
    } = {
      x: normalizeDenseF64(point.x, joinAstPath(astPath, "x")),
      y: normalizeDenseF64(point.y, joinAstPath(astPath, "y")),
      size: normalizeDenseF64(point.size, joinAstPath(astPath, "size")),
    };
    if (point.label !== undefined) out.label = point.label;
    return out;
  });
}

export function normalizeBubbleSeries(
  series: BubbleSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BubbleSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, BUBBLE_SERIES_KEYS, "bubble series", astPath);
    const points = normalizeDenseObjectArray(
      series.points,
      joinAstPath(astPath, "points"),
      seen,
      normalizeBubblePoint,
    );
    const out: {
      name: string;
      points: readonly BubblePointSpec[];
      color?: string;
    } = {
      name: series.name,
      points,
    };
    if (series.color !== undefined) out.color = series.color;
    return out;
  });
}

export function normalizeBubbleFields<TLimits>(
  spec: Omit<BubbleSpec, "type" | "xLim" | "yLim"> & {
    readonly xLim?: TLimits;
    readonly yLim?: TLimits;
  },
  astPath: string,
  seen: Set<object>,
  normalizeLimits: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): BubbleSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? BUBBLE_KEYS.spec : BUBBLE_KEYS.options,
      "bubble",
      astPath,
    );
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBubbleSeries,
    );
    const out: MutableXyChrome & {
      type: "bubble";
      series: readonly BubbleSeriesSpec[];
      xAxisLabel?: string;
      yAxisLabel?: string;
      xValueFmt?: string;
      yValueFmt?: string;
      xLim?: AxisLimitsSpec;
      yLim?: AxisLimitsSpec;
      xDomainMode?: ValueDomainMode;
      yDomainMode?: ValueDomainMode;
      xScale?: NumericScaleKind;
      yScale?: NumericScaleKind;
      sizeLabel?: string;
      sizeFmt?: string;
      sizeMax?: number;
      sizeLegendLoc?: BubbleSizeLegendLoc;
      sizeLegendStyle?: BubbleSizeLegendStyle;
      fillOpacity?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly XyChartMarkSpec[];
    } = {
      type: "bubble",
      series,
    };

    assignXyChartAxes(out, spec, astPath, seen, normalizeLimits);
    if (spec.sizeLabel !== undefined) out.sizeLabel = spec.sizeLabel;
    if (spec.sizeFmt !== undefined) out.sizeFmt = spec.sizeFmt;
    if (spec.sizeMax !== undefined) {
      out.sizeMax = normalizeFiniteF64(spec.sizeMax, joinAstPath(astPath, "sizeMax"));
    }
    if (spec.sizeLegendLoc !== undefined) out.sizeLegendLoc = spec.sizeLegendLoc;
    if (spec.sizeLegendStyle !== undefined) out.sizeLegendStyle = spec.sizeLegendStyle;
    if (spec.fillOpacity !== undefined) {
      out.fillOpacity = normalizeFiniteNumber(
        spec.fillOpacity,
        joinAstPath(astPath, "fillOpacity"),
      );
    }
    assignXyLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeBubbleSpec(
  spec: Omit<BubbleSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): BubbleSpec {
  return normalizeBubbleFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizeXyLinePoint(
  point: XyLinePointSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): XyLinePointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
    assertAllowedKeys(point, XY_LINE_POINT_KEYS, "xyLines point", astPath);
    return {
      x: normalizeDenseF64(point.x, joinAstPath(astPath, "x")),
      y: normalizeDenseF64(point.y, joinAstPath(astPath, "y")),
    };
  });
}

export function normalizeXyLineSeries(
  series: XyLineSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): XyLineSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    assertAllowedKeys(series, XY_LINE_SERIES_KEYS, "xyLines series", astPath);
    const points = normalizeDenseObjectArray(
      series.points,
      joinAstPath(astPath, "points"),
      seen,
      normalizeXyLinePoint,
    );
    const out: {
      name: string;
      points: readonly XyLinePointSpec[];
      color?: string;
      lineStyle?: StrokeStyle;
      marker?: SeriesMarker;
      emphasis?: SeriesEmphasis;
      markerPlacement?: MarkerPlacement;
    } = {
      name: series.name,
      points,
    };
    if (series.color !== undefined) out.color = series.color;
    if (series.lineStyle !== undefined) out.lineStyle = series.lineStyle;
    if (series.marker !== undefined) out.marker = series.marker;
    if (series.emphasis !== undefined) out.emphasis = series.emphasis;
    if (series.markerPlacement !== undefined) out.markerPlacement = series.markerPlacement;
    return out;
  });
}

export function normalizeXyLinesFields<TLimits>(
  spec: Omit<XyLinesSpec, "type" | "xLim" | "yLim"> & {
    readonly xLim?: TLimits;
    readonly yLim?: TLimits;
  },
  astPath: string,
  seen: Set<object>,
  normalizeLimits: AxisLimitsNormalizer<TLimits>,
  mode: KeyMode = "options",
): XyLinesSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? XY_LINES_KEYS.spec : XY_LINES_KEYS.options,
      "xyLines",
      astPath,
    );
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeXyLineSeries,
    );
    const out: MutableXyChrome & {
      type: "xyLines";
      series: readonly XyLineSeriesSpec[];
      xAxisLabel?: string;
      yAxisLabel?: string;
      xValueFmt?: string;
      yValueFmt?: string;
      xLim?: AxisLimitsSpec;
      yLim?: AxisLimitsSpec;
      xDomainMode?: ValueDomainMode;
      yDomainMode?: ValueDomainMode;
      xScale?: NumericScaleKind;
      yScale?: NumericScaleKind;
      interpolation?: LineInterpolation;
      endLabels?: EndLabelMode;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly XyChartMarkSpec[];
    } = {
      type: "xyLines",
      series,
    };

    assignXyChartAxes(out, spec, astPath, seen, normalizeLimits);
    if (spec.interpolation !== undefined) out.interpolation = spec.interpolation;
    if (spec.endLabels !== undefined) out.endLabels = spec.endLabels;
    assignXyLegendChromeAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeXyLinesSpec(
  spec: Omit<XyLinesSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): XyLinesSpec {
  return normalizeXyLinesFields(spec, astPath, seen, normalizeAxisLimitsSpec, mode);
}

export function normalizePieSlice(
  slice: PieSliceSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): PieSliceSpec {
  return withObjectCycleGuard(slice, astPath, seen, () => {
    assertAllowedKeys(slice, PIE_SLICE_KEYS, "pie slice", astPath);
    const out: {
      label: string;
      value: number;
      color?: string;
    } = {
      label: slice.label,
      value: normalizeDenseF64(slice.value, joinAstPath(astPath, "value")),
    };
    if (slice.color !== undefined) out.color = slice.color;
    return out;
  });
}

function assignPolarCommonFields(
  out: {
    valueFmt?: string;
    percentFmt?: string;
    sliceLabels?: SliceLabelMode;
    labelPlacement?: SliceLabelPlacement;
    legendLoc?: PieLegendLoc;
    legendNcol?: number;
  },
  spec: {
    readonly valueFmt?: string;
    readonly percentFmt?: string;
    readonly sliceLabels?: SliceLabelMode;
    readonly labelPlacement?: SliceLabelPlacement;
    readonly legendLoc?: PieLegendLoc;
    readonly legendNcol?: number;
  },
  astPath: string,
): void {
  if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
  if (spec.percentFmt !== undefined) out.percentFmt = spec.percentFmt;
  if (spec.sliceLabels !== undefined) out.sliceLabels = spec.sliceLabels;
  if (spec.labelPlacement !== undefined) out.labelPlacement = spec.labelPlacement;
  if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
  if (spec.legendNcol !== undefined) {
    out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
  }
}

export function normalizePieSpec(
  spec: Omit<PieSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): PieSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(spec, mode === "spec" ? PIE_KEYS.spec : PIE_KEYS.options, "pie", astPath);
    const slices = normalizeDenseObjectArray(
      spec.slices,
      joinAstPath(astPath, "slices"),
      seen,
      normalizePieSlice,
    );
    const out: {
      type: "pie";
      slices: readonly PieSliceSpec[];
      valueFmt?: string;
      percentFmt?: string;
      sliceLabels?: SliceLabelMode;
      labelPlacement?: SliceLabelPlacement;
      legendLoc?: PieLegendLoc;
      legendNcol?: number;
    } = {
      type: "pie",
      slices,
    };
    assignPolarCommonFields(out, spec, astPath);
    return out;
  });
}

export function normalizeDonutSpec(
  spec: Omit<DonutSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): DonutSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? DONUT_KEYS.spec : DONUT_KEYS.options,
      "donut",
      astPath,
    );
    const slices = normalizeDenseObjectArray(
      spec.slices,
      joinAstPath(astPath, "slices"),
      seen,
      normalizePieSlice,
    );
    const out: {
      type: "donut";
      slices: readonly PieSliceSpec[];
      innerRadiusRatio?: number;
      centerValue?: string;
      centerLabel?: string;
      valueFmt?: string;
      percentFmt?: string;
      sliceLabels?: SliceLabelMode;
      labelPlacement?: SliceLabelPlacement;
      legendLoc?: PieLegendLoc;
      legendNcol?: number;
    } = {
      type: "donut",
      slices,
    };
    if (spec.innerRadiusRatio !== undefined) {
      out.innerRadiusRatio = normalizeFiniteNumber(
        spec.innerRadiusRatio,
        joinAstPath(astPath, "innerRadiusRatio"),
      );
    }
    if (spec.centerValue !== undefined) out.centerValue = spec.centerValue;
    if (spec.centerLabel !== undefined) out.centerLabel = spec.centerLabel;
    assignPolarCommonFields(out, spec, astPath);
    return out;
  });
}

export function normalizeSankeyNode(
  node: SankeyNodeSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): SankeyNodeSpec {
  return withObjectCycleGuard(node, astPath, seen, () => {
    assertAllowedKeys(node, SANKEY_NODE_KEYS, "sankey node", astPath);
    const out: {
      id: string;
      label: string;
      color?: string;
      value?: number;
    } = {
      id: node.id,
      label: node.label,
    };
    if (node.color !== undefined) out.color = node.color;
    if (node.value !== undefined) {
      out.value = normalizeFiniteF64(node.value, joinAstPath(astPath, "value"));
    }
    return out;
  });
}

export function normalizeSankeyStage(
  stage: SankeyStageSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): SankeyStageSpec {
  return withObjectCycleGuard(stage, astPath, seen, () => {
    assertAllowedKeys(stage, SANKEY_STAGE_KEYS, "sankey stage", astPath);
    const nodes = normalizeDenseObjectArray(
      stage.nodes,
      joinAstPath(astPath, "nodes"),
      seen,
      normalizeSankeyNode,
    );
    const out: {
      label?: string;
      nodes: readonly SankeyNodeSpec[];
    } = stage.label !== undefined ? { label: stage.label, nodes } : { nodes };
    return out;
  });
}

export function normalizeSankeyLink(
  link: SankeyLinkSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): SankeyLinkSpec {
  return withObjectCycleGuard(link, astPath, seen, () => {
    assertAllowedKeys(link, SANKEY_LINK_KEYS, "sankey link", astPath);
    const out: {
      source: string;
      target: string;
      value: number;
      color?: string;
    } = {
      source: link.source,
      target: link.target,
      value: normalizeDenseF64(link.value, joinAstPath(astPath, "value")),
    };
    if (link.color !== undefined) out.color = link.color;
    return out;
  });
}

export function normalizeSankeySpec(
  spec: Omit<SankeySpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): SankeySpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? SANKEY_KEYS.spec : SANKEY_KEYS.options,
      "sankey",
      astPath,
    );
    const stages = normalizeDenseObjectArray(
      spec.stages,
      joinAstPath(astPath, "stages"),
      seen,
      normalizeSankeyStage,
    );
    const links = normalizeDenseObjectArray(
      spec.links,
      joinAstPath(astPath, "links"),
      seen,
      normalizeSankeyLink,
    );
    const out: {
      type: "sankey";
      stages: readonly SankeyStageSpec[];
      links: readonly SankeyLinkSpec[];
      valueFmt?: string;
      percentFmt?: string;
      nodeLabels?: SankeyNodeLabelMode;
      linkColorMode?: SankeyLinkColorMode;
      fillOpacity?: number;
    } = {
      type: "sankey",
      stages,
      links,
    };
    if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
    if (spec.percentFmt !== undefined) out.percentFmt = spec.percentFmt;
    if (spec.nodeLabels !== undefined) out.nodeLabels = spec.nodeLabels;
    if (spec.linkColorMode !== undefined) out.linkColorMode = spec.linkColorMode;
    if (spec.fillOpacity !== undefined) {
      out.fillOpacity = normalizeFiniteNumber(
        spec.fillOpacity,
        joinAstPath(astPath, "fillOpacity"),
      );
    }
    return out;
  });
}

export function normalizeTreemapItem(
  item: TreemapItemSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): TreemapItemSpec {
  return withObjectCycleGuard(item, astPath, seen, () => {
    assertAllowedKeys(item, TREEMAP_ITEM_KEYS, "treemap item", astPath);
    const out: {
      label: string;
      value: number;
      color?: string;
    } = {
      label: item.label,
      value: normalizeDenseF64(item.value, joinAstPath(astPath, "value")),
    };
    if (item.color !== undefined) out.color = item.color;
    return out;
  });
}

export function normalizeTreemapGroup(
  group: TreemapGroupSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): TreemapGroupSpec {
  return withObjectCycleGuard(group, astPath, seen, () => {
    assertAllowedKeys(group, TREEMAP_GROUP_KEYS, "treemap group", astPath);
    const items = normalizeDenseObjectArray(
      group.items,
      joinAstPath(astPath, "items"),
      seen,
      normalizeTreemapItem,
    );
    const out: {
      label: string;
      items: readonly TreemapItemSpec[];
      color?: string;
    } = {
      label: group.label,
      items,
    };
    if (group.color !== undefined) out.color = group.color;
    return out;
  });
}

export function normalizeTreemapSpec(
  spec: Omit<TreemapSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): TreemapSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? TREEMAP_KEYS.spec : TREEMAP_KEYS.options,
      "treemap",
      astPath,
    );
    const items = normalizeDenseObjectArray(
      spec.items,
      joinAstPath(astPath, "items"),
      seen,
      normalizeTreemapItem,
    );
    const out: {
      type: "treemap";
      items: readonly TreemapItemSpec[];
      sort?: TreemapSort;
      valueFmt?: string;
      percentFmt?: string;
      tileLabels?: TreemapLabelMode;
      legendLoc?: TreemapLegendLoc;
      legendNcol?: number;
    } = {
      type: "treemap",
      items,
    };
    if (spec.sort !== undefined) out.sort = spec.sort;
    if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
    if (spec.percentFmt !== undefined) out.percentFmt = spec.percentFmt;
    if (spec.tileLabels !== undefined) out.tileLabels = spec.tileLabels;
    if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
    if (spec.legendNcol !== undefined) {
      out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
    }
    return out;
  });
}

export function normalizeGroupedTreemapSpec(
  spec: Omit<GroupedTreemapSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: KeyMode = "options",
): GroupedTreemapSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    assertAllowedKeys(
      spec,
      mode === "spec" ? GROUPED_TREEMAP_KEYS.spec : GROUPED_TREEMAP_KEYS.options,
      "groupedTreemap",
      astPath,
    );
    const groups = normalizeDenseObjectArray(
      spec.groups,
      joinAstPath(astPath, "groups"),
      seen,
      normalizeTreemapGroup,
    );
    const out: {
      type: "groupedTreemap";
      groups: readonly TreemapGroupSpec[];
      tiling?: TreemapTiling;
      sort?: TreemapSort;
      valueFmt?: string;
      percentFmt?: string;
      tileLabels?: TreemapLabelMode;
      tilePercentBase?: TreemapPercentBase;
      groupLabels?: TreemapLabelMode;
      showGroupTotals?: boolean;
      legendLoc?: TreemapLegendLoc;
      legendNcol?: number;
    } = {
      type: "groupedTreemap",
      groups,
    };
    if (spec.tiling !== undefined) out.tiling = spec.tiling;
    if (spec.sort !== undefined) out.sort = spec.sort;
    if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
    if (spec.percentFmt !== undefined) out.percentFmt = spec.percentFmt;
    if (spec.tileLabels !== undefined) out.tileLabels = spec.tileLabels;
    if (spec.tilePercentBase !== undefined) out.tilePercentBase = spec.tilePercentBase;
    if (spec.groupLabels !== undefined) out.groupLabels = spec.groupLabels;
    if (spec.showGroupTotals !== undefined) out.showGroupTotals = spec.showGroupTotals;
    if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
    if (spec.legendNcol !== undefined) {
      out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
    }
    return out;
  });
}

export function normalizeChartSpec(
  spec: ChartSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ChartSpec {
  assertObjectInput(spec, astPath);
  switch (spec.type) {
    case "timelineBars":
      return normalizeTimelineBarsSpec(spec, astPath, seen, "spec");
    case "stackedTimelineBars":
      return normalizeStackedTimelineBarsSpec(spec, astPath, seen, "spec");
    case "groupedBars":
      return normalizeGroupedBarsSpec(spec, astPath, seen, "spec");
    case "multiScenarioLines":
      return normalizeMultiScenarioLinesSpec(spec, astPath, seen, "spec");
    case "stackedArea":
      return normalizeStackedAreaSpec(spec, astPath, seen, "spec");
    case "varianceBridge":
      return normalizeVarianceBridgeSpec(spec, astPath, seen, "spec");
    case "horizontalBars":
      return normalizeHorizontalBarsSpec(spec, astPath, seen, "spec");
    case "groupedHorizontalBars":
      return normalizeGroupedHorizontalBarsSpec(spec, astPath, seen, "spec");
    case "stackedHorizontalBars":
      return normalizeStackedHorizontalBarsSpec(spec, astPath, seen, "spec");
    case "footballField":
      return normalizeFootballFieldSpec(spec, astPath, seen, "spec");
    case "scatter":
      return normalizeScatterSpec(spec, astPath, seen, "spec");
    case "bubble":
      return normalizeBubbleSpec(spec, astPath, seen, "spec");
    case "xyLines":
      return normalizeXyLinesSpec(spec, astPath, seen, "spec");
    case "pie":
      return normalizePieSpec(spec, astPath, seen, "spec");
    case "donut":
      return normalizeDonutSpec(spec, astPath, seen, "spec");
    case "sankey":
      return normalizeSankeySpec(spec, astPath, seen, "spec");
    case "treemap":
      return normalizeTreemapSpec(spec, astPath, seen, "spec");
    case "groupedTreemap":
      return normalizeGroupedTreemapSpec(spec, astPath, seen, "spec");
    default:
      return assertNeverTag(spec, astPath);
  }
}
