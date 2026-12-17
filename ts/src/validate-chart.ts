import { F10Error } from "./errors.js";
import type {
  AreaSeriesSpec,
  AxisLimitsSpec,
  BandSpanSpec,
  BarColorMode,
  BarSeriesSpec,
  BubblePointSpec,
  BubbleSeriesSpec,
  BubbleSizeLegendLoc,
  BubbleSpec,
  CategoryLinePosition,
  ChartLegendLoc,
  ChartMarkSpec,
  ChartMarkerShape,
  ChartSpec,
  DonutSpec,
  EndLabelMode,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GroupedBarsSpec,
  GroupedHorizontalBarsSpec,
  GroupedTreemapSpec,
  HorizontalBarsSpec,
  LineOverlayAxisSpec,
  LineOverlayMarkSpec,
  LineSeriesSpec,
  MarkLabelPlacement,
  MultiScenarioLinesSpec,
  PieLegendLoc,
  PieSliceSpec,
  PieSpec,
  PrimaryLineOverlayAxisSpec,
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
  SeriesMarker,
  SliceLabelMode,
  SliceLabelPlacement,
  StackedAreaSpec,
  StackedHorizontalBarsSpec,
  StackedTimelineBarsSpec,
  StackMode,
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
  XyBandSpanSpec,
  XyChartMarkSpec,
} from "./spec.js";
import {
  assertArrayInput,
  assertNeverTag,
  assertObjectInput,
  joinAstPath,
  mapDense,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  withCycleGuard,
  withObjectCycleGuard,
} from "./validate.js";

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
  return withObjectCycleGuard(limits, astPath, seen, () => ({
    min: normalizeFiniteF64(limits.min, joinAstPath(astPath, "min")),
    max: normalizeFiniteF64(limits.max, joinAstPath(astPath, "max")),
  }));
}

export function normalizeBandSpan(
  span: BandSpanSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BandSpanSpec {
  assertObjectInput(span, astPath);
  switch (span.type) {
    case "value":
      return withObjectCycleGuard(span, astPath, seen, () => ({
        type: "value",
        start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
        end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
      }));
    case "category":
      return withObjectCycleGuard(span, astPath, seen, () => ({
        type: "category",
        startIndex: normalizeFiniteNumber(span.startIndex, joinAstPath(astPath, "startIndex")),
        endIndex: normalizeFiniteNumber(span.endIndex, joinAstPath(astPath, "endIndex")),
      }));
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
      return withObjectCycleGuard(span, astPath, seen, () => ({
        type: "x",
        start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
        end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
      }));
    case "y":
      return withObjectCycleGuard(span, astPath, seen, () => ({
        type: "y",
        start: normalizeFiniteF64(span.start, joinAstPath(astPath, "start")),
        end: normalizeFiniteF64(span.end, joinAstPath(astPath, "end")),
      }));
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
        const out: {
          type: "callout";
          x: number;
          y: number;
          text: string;
          color?: string;
        } = {
          type: "callout",
          x: normalizeFiniteF64(mark.x, joinAstPath(astPath, "x")),
          y: normalizeFiniteF64(mark.y, joinAstPath(astPath, "y")),
          text: mark.text,
        };
        if (mark.color !== undefined) out.color = mark.color;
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
        return { type: "primary" };
      case "secondary": {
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
): LineOverlayMarkSpec {
  return withObjectCycleGuard(mark, astPath, seen, () => {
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
      marker?: SeriesMarker;
      showValues?: boolean;
    } = {
      type: "lineOverlay",
      values,
      axis,
    };
    if (mark.label !== undefined) out.label = mark.label;
    if (mark.color !== undefined) out.color = mark.color;
    if (mark.lineStyle !== undefined) out.lineStyle = mark.lineStyle;
    if (mark.marker !== undefined) out.marker = mark.marker;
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
        const out: {
          type: "callout";
          categoryIndex: number;
          value: number;
          text: string;
          color?: string;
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
        return out;
      });
    case "growthArrow":
      return withObjectCycleGuard(mark, astPath, seen, () => {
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
        return out;
      });
    case "lineOverlay":
      return normalizeLineOverlayFields(mark, astPath, seen, normalizeAxisLimitsSpec);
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

export function normalizeBarSeries(
  series: BarSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BarSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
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

export function normalizeLineSeries(
  series: LineSeriesSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): LineSeriesSpec {
  return withObjectCycleGuard(series, astPath, seen, () => {
    const values = normalizeSparseValuesArray(series.values, astPath, seen);
    const out: {
      name: string;
      values: readonly (number | null)[];
      color?: string;
      lineStyle?: StrokeStyle;
      marker?: SeriesMarker;
    } = {
      name: series.name,
      values,
    };
    if (series.color !== undefined) out.color = series.color;
    if (series.lineStyle !== undefined) out.lineStyle = series.lineStyle;
    if (series.marker !== undefined) out.marker = series.marker;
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
  return withCycleGuard(categories, categoriesPath, seen, () => [...categories]);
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

function assignLegendAndMarks<TMark>(
  out: {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
    marks?: readonly TMark[];
  },
  spec: {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
    readonly marks?: readonly TMark[];
  },
  astPath: string,
  seen: Set<object>,
  normalizeMark: (mark: TMark, markPath: string, seen: Set<object>) => TMark,
): void {
  if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
  if (spec.legendNcol !== undefined) {
    out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
  }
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

function assignChartLegendAndMarks(
  out: {
    legendLoc?: ChartLegendLoc;
    legendNcol?: number;
    marks?: readonly ChartMarkSpec[];
  },
  spec: {
    readonly legendLoc?: ChartLegendLoc;
    readonly legendNcol?: number;
    readonly marks?: readonly ChartMarkSpec[];
  },
  astPath: string,
  seen: Set<object>,
): void {
  assignLegendAndMarks(out, spec, astPath, seen, normalizeChartMark);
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
}

export function normalizeTimelineBarsFields<TLimits>(
  spec: Omit<TimelineBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): TimelineBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const values = normalizeDenseValuesArray(spec.values, astPath, seen);

    const out: {
      type: "timelineBars";
      categories: readonly string[];
      values: readonly number[];
      forecastStart?: number;
      actualColor?: string;
      forecastColor?: string;
      actualLabel?: string;
      forecastLabel?: string;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showValues?: boolean;
      categoryTickStep?: number;
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "timelineBars",
      categories,
      values,
    };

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
    assignChartAxisAndYLim(out, spec, astPath, seen, normalizeYLim);
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    assignCategoryTickStep(out, spec, astPath);
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeTimelineBarsSpec(
  spec: Omit<TimelineBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): TimelineBarsSpec {
  return normalizeTimelineBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeStackedTimelineBarsFields<TLimits>(
  spec: Omit<StackedTimelineBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): StackedTimelineBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: {
      type: "stackedTimelineBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      forecastStart?: number;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showTotals?: boolean;
      segmentLabels?: SegmentLabelMode;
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
    if (spec.segmentLabels !== undefined) out.segmentLabels = spec.segmentLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedTimelineBarsSpec(
  spec: Omit<StackedTimelineBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): StackedTimelineBarsSpec {
  return normalizeStackedTimelineBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeGroupedBarsFields<TLimits>(
  spec: Omit<GroupedBarsSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): GroupedBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: {
      type: "groupedBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      showValues?: boolean;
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
    assignCategoryTickStep(out, spec, astPath);
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeGroupedBarsSpec(
  spec: Omit<GroupedBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): GroupedBarsSpec {
  return normalizeGroupedBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeMultiScenarioLinesFields<TLimits>(
  spec: Omit<MultiScenarioLinesSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): MultiScenarioLinesSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeLineSeries,
    );

    const out: {
      type: "multiScenarioLines";
      categories: readonly string[];
      series: readonly LineSeriesSpec[];
      forecastStart?: number;
      axisLabel?: string;
      valueFmt?: string;
      yLim?: AxisLimitsSpec;
      domainMode?: ValueDomainMode;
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
    if (spec.endLabels !== undefined) out.endLabels = spec.endLabels;
    assignCategoryTickStep(out, spec, astPath);
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeMultiScenarioLinesSpec(
  spec: Omit<MultiScenarioLinesSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): MultiScenarioLinesSpec {
  return normalizeMultiScenarioLinesFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeStackedAreaFields<TLimits>(
  spec: Omit<StackedAreaSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): StackedAreaSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: {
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
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedAreaSpec(
  spec: Omit<StackedAreaSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): StackedAreaSpec {
  return normalizeStackedAreaFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeVarianceBridgeStep(
  step: VarianceBridgeStepSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): VarianceBridgeStepSpec {
  return withObjectCycleGuard(step, astPath, seen, () => ({
    label: step.label,
    kind: step.kind,
    value: normalizeDenseF64(step.value, joinAstPath(astPath, "value")),
  }));
}

export function normalizeVarianceBridgeFields<TLimits>(
  spec: Omit<VarianceBridgeSpec, "type" | "yLim"> & { readonly yLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeYLim: AxisLimitsNormalizer<TLimits>,
): VarianceBridgeSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const steps = normalizeDenseObjectArray(
      spec.steps,
      joinAstPath(astPath, "steps"),
      seen,
      normalizeVarianceBridgeStep,
    );

    const out: {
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
    assignCategoryTickStep(out, spec, astPath);
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeVarianceBridgeSpec(
  spec: Omit<VarianceBridgeSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): VarianceBridgeSpec {
  return normalizeVarianceBridgeFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeHorizontalBarsFields<TLimits>(
  spec: Omit<HorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
): HorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const values = normalizeDenseValuesArray(spec.values, astPath, seen);

    const out: {
      type: "horizontalBars";
      categories: readonly string[];
      values: readonly number[];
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
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly ChartMarkSpec[];
    } = {
      type: "horizontalBars",
      categories,
      values,
    };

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
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeHorizontalBarsSpec(
  spec: Omit<HorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): HorizontalBarsSpec {
  return normalizeHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeGroupedHorizontalBarsFields<TLimits>(
  spec: Omit<GroupedHorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
): GroupedHorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: {
      type: "groupedHorizontalBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      showValues?: boolean;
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
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeGroupedHorizontalBarsSpec(
  spec: Omit<GroupedHorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): GroupedHorizontalBarsSpec {
  return normalizeGroupedHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeStackedHorizontalBarsFields<TLimits>(
  spec: Omit<StackedHorizontalBarsSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
): StackedHorizontalBarsSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const categories = normalizeCategoriesArray(spec.categories, astPath, seen);
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBarSeries,
    );

    const out: {
      type: "stackedHorizontalBars";
      categories: readonly string[];
      series: readonly BarSeriesSpec[];
      axisLabel?: string;
      valueFmt?: string;
      xLim?: AxisLimitsSpec;
      showTotals?: boolean;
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
    if (spec.segmentLabels !== undefined) out.segmentLabels = spec.segmentLabels;
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeStackedHorizontalBarsSpec(
  spec: Omit<StackedHorizontalBarsSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): StackedHorizontalBarsSpec {
  return normalizeStackedHorizontalBarsFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeFootballFieldRange(
  range: FootballFieldRangeSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): FootballFieldRangeSpec {
  return withObjectCycleGuard(range, astPath, seen, () => {
    const out: {
      label: string;
      low: number;
      high: number;
      midpoint?: number;
      color?: string;
    } = {
      label: range.label,
      low: normalizeDenseF64(range.low, joinAstPath(astPath, "low")),
      high: normalizeDenseF64(range.high, joinAstPath(astPath, "high")),
    };
    if (range.midpoint !== undefined) {
      out.midpoint = normalizeFiniteF64(range.midpoint, joinAstPath(astPath, "midpoint"));
    }
    if (range.color !== undefined) out.color = range.color;
    return out;
  });
}

export function normalizeFootballFieldFields<TLimits>(
  spec: Omit<FootballFieldSpec, "type" | "xLim"> & { readonly xLim?: TLimits },
  astPath: string,
  seen: Set<object>,
  normalizeXLim: AxisLimitsNormalizer<TLimits>,
): FootballFieldSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const ranges = normalizeDenseObjectArray(
      spec.ranges,
      joinAstPath(astPath, "ranges"),
      seen,
      normalizeFootballFieldRange,
    );

    const out: {
      type: "footballField";
      ranges: readonly FootballFieldRangeSpec[];
      barColor?: string;
      midpointColor?: string;
      rangeLabel?: string;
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

    if (spec.barColor !== undefined) out.barColor = spec.barColor;
    if (spec.midpointColor !== undefined) out.midpointColor = spec.midpointColor;
    if (spec.rangeLabel !== undefined) out.rangeLabel = spec.rangeLabel;
    if (spec.midpointLabel !== undefined) out.midpointLabel = spec.midpointLabel;
    assignChartAxisAndXLim(out, spec, astPath, seen, normalizeXLim);
    if (spec.domainMode !== undefined) out.domainMode = spec.domainMode;
    if (spec.showValues !== undefined) out.showValues = spec.showValues;
    assignChartLegendAndMarks(out, spec, astPath, seen);
    return out;
  });
}

export function normalizeFootballFieldSpec(
  spec: Omit<FootballFieldSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): FootballFieldSpec {
  return normalizeFootballFieldFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeScatterPoint(
  point: ScatterPointSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ScatterPointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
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
): ScatterSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeScatterSeries,
    );
    const out: {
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
      legendLoc?: ChartLegendLoc;
      legendNcol?: number;
      marks?: readonly XyChartMarkSpec[];
    } = {
      type: "scatter",
      series,
    };

    assignXyChartAxes(out, spec, astPath, seen, normalizeLimits);
    assignLegendAndMarks(out, spec, astPath, seen, normalizeXyChartMark);
    return out;
  });
}

export function normalizeScatterSpec(
  spec: Omit<ScatterSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): ScatterSpec {
  return normalizeScatterFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizeBubblePoint(
  point: BubblePointSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): BubblePointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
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
): BubbleSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const series = normalizeDenseObjectArray(
      spec.series,
      joinAstPath(astPath, "series"),
      seen,
      normalizeBubbleSeries,
    );
    const out: {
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
      sizeLabel?: string;
      sizeFmt?: string;
      sizeMax?: number;
      sizeLegendLoc?: BubbleSizeLegendLoc;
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
    if (spec.fillOpacity !== undefined) {
      out.fillOpacity = normalizeFiniteNumber(
        spec.fillOpacity,
        joinAstPath(astPath, "fillOpacity"),
      );
    }
    assignLegendAndMarks(out, spec, astPath, seen, normalizeXyChartMark);
    return out;
  });
}

export function normalizeBubbleSpec(
  spec: Omit<BubbleSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): BubbleSpec {
  return normalizeBubbleFields(spec, astPath, seen, normalizeAxisLimitsSpec);
}

export function normalizePieSlice(
  slice: PieSliceSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): PieSliceSpec {
  return withObjectCycleGuard(slice, astPath, seen, () => {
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
): PieSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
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
): DonutSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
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
): SankeySpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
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
): TreemapSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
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
): GroupedTreemapSpec {
  return withObjectCycleGuard(spec, astPath, seen, () => {
    const groups = normalizeDenseObjectArray(
      spec.groups,
      joinAstPath(astPath, "groups"),
      seen,
      normalizeTreemapGroup,
    );
    const out: {
      type: "groupedTreemap";
      groups: readonly TreemapGroupSpec[];
      sort?: TreemapSort;
      valueFmt?: string;
      percentFmt?: string;
      tileLabels?: TreemapLabelMode;
      groupLabels?: TreemapLabelMode;
      legendLoc?: TreemapLegendLoc;
      legendNcol?: number;
    } = {
      type: "groupedTreemap",
      groups,
    };
    if (spec.sort !== undefined) out.sort = spec.sort;
    if (spec.valueFmt !== undefined) out.valueFmt = spec.valueFmt;
    if (spec.percentFmt !== undefined) out.percentFmt = spec.percentFmt;
    if (spec.tileLabels !== undefined) out.tileLabels = spec.tileLabels;
    if (spec.groupLabels !== undefined) out.groupLabels = spec.groupLabels;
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
      return normalizeTimelineBarsSpec(spec, astPath, seen);
    case "stackedTimelineBars":
      return normalizeStackedTimelineBarsSpec(spec, astPath, seen);
    case "groupedBars":
      return normalizeGroupedBarsSpec(spec, astPath, seen);
    case "multiScenarioLines":
      return normalizeMultiScenarioLinesSpec(spec, astPath, seen);
    case "stackedArea":
      return normalizeStackedAreaSpec(spec, astPath, seen);
    case "varianceBridge":
      return normalizeVarianceBridgeSpec(spec, astPath, seen);
    case "horizontalBars":
      return normalizeHorizontalBarsSpec(spec, astPath, seen);
    case "groupedHorizontalBars":
      return normalizeGroupedHorizontalBarsSpec(spec, astPath, seen);
    case "stackedHorizontalBars":
      return normalizeStackedHorizontalBarsSpec(spec, astPath, seen);
    case "footballField":
      return normalizeFootballFieldSpec(spec, astPath, seen);
    case "scatter":
      return normalizeScatterSpec(spec, astPath, seen);
    case "bubble":
      return normalizeBubbleSpec(spec, astPath, seen);
    case "pie":
      return normalizePieSpec(spec, astPath, seen);
    case "donut":
      return normalizeDonutSpec(spec, astPath, seen);
    case "sankey":
      return normalizeSankeySpec(spec, astPath, seen);
    case "treemap":
      return normalizeTreemapSpec(spec, astPath, seen);
    case "groupedTreemap":
      return normalizeGroupedTreemapSpec(spec, astPath, seen);
    default:
      return assertNeverTag(spec, astPath);
  }
}
