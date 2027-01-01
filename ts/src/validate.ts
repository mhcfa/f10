import { F10Error, describeError, formatUnknownValue, isF10Error } from "./errors.js";
import type {
  BandSpanSpec,
  CellFillSpec,
  ChartMarkSpec,
  ChartSpec,
  DocumentSpec,
  FillSpec,
  GradientPointSpec,
  GradientStopSpec,
  GridColumnTrackSpec,
  GridRowTrackSpec,
  InlineSpec,
  LinearGradientFillSpec,
  LineOverlayAxisSpec,
  ListMarkerSpec,
  SlotSizeSpec,
  SolidFillSpec,
  SpanStyleSpec,
  TableBorderSpec,
  TableColumnWidthSpec,
  ThemeSpec,
  XyBandSpanSpec,
  XyChartMarkSpec,
} from "./spec.js";

const SIMPLE_IDENTIFIER_RE = /^[A-Za-z_$][A-Za-z0-9_$]*$/;

type WalkContext =
  | "root"
  | "themesMap"
  | "themeObj"
  | "themeSubMap"
  | "pagesArray"
  | "pageObj"
  | "nodeObj"
  | "childItemsArray"
  | "childItemObj"
  | "connectorsArray"
  | "connectorObj"
  | "busBranchesArray"
  | "busBranchObj"
  | "connectorLabelsArray"
  | "connectorLabelObj"
  | "chartSpecObj"
  | "axisLimitsObj"
  | "chartSeriesArray"
  | "chartSeriesObj"
  | "chartStepsArray"
  | "chartStepObj"
  | "chartRangesArray"
  | "chartRangeObj"
  | "xySeriesArray"
  | "xySeriesObj"
  | "xyPointsArray"
  | "xyPointObj"
  | "bubbleSeriesArray"
  | "bubbleSeriesObj"
  | "bubblePointsArray"
  | "bubblePointObj"
  | "pieSlicesArray"
  | "pieSliceObj"
  | "sankeyStagesArray"
  | "sankeyStageObj"
  | "sankeyNodesArray"
  | "sankeyNodeObj"
  | "sankeyLinksArray"
  | "sankeyLinkObj"
  | "treemapItemsArray"
  | "treemapItemObj"
  | "treemapGroupsArray"
  | "treemapGroupObj"
  | "chartMarksArray"
  | "chartMarkObj"
  | "bandSpanObj"
  | "xyChartMarksArray"
  | "xyChartMarkObj"
  | "xyBandSpanObj"
  | "lineOverlayAxisObj"
  | "f64Array"
  | "f64"
  | "normal";

function buildTagFieldMap(
  table: Readonly<Record<string, Readonly<Record<string, WalkContext>>>>,
): ReadonlyMap<string, ReadonlyMap<string, WalkContext>> {
  return new Map(
    Object.entries(table).map(([tag, fields]) => [tag, new Map(Object.entries(fields))]),
  );
}

const CHART_SPEC_WALK_FIELDS: Readonly<
  Record<ChartSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  timelineBars: { values: "f64Array", yLim: "axisLimitsObj", marks: "chartMarksArray" },
  stackedTimelineBars: {
    series: "chartSeriesArray",
    yLim: "axisLimitsObj",
    marks: "chartMarksArray",
  },
  groupedBars: { series: "chartSeriesArray", yLim: "axisLimitsObj", marks: "chartMarksArray" },
  multiScenarioLines: {
    series: "chartSeriesArray",
    yLim: "axisLimitsObj",
    marks: "chartMarksArray",
  },
  stackedArea: {
    series: "chartSeriesArray",
    yLim: "axisLimitsObj",
    marks: "chartMarksArray",
  },
  varianceBridge: { steps: "chartStepsArray", yLim: "axisLimitsObj", marks: "chartMarksArray" },
  horizontalBars: { values: "f64Array", xLim: "axisLimitsObj", marks: "chartMarksArray" },
  groupedHorizontalBars: {
    series: "chartSeriesArray",
    xLim: "axisLimitsObj",
    marks: "chartMarksArray",
  },
  stackedHorizontalBars: {
    series: "chartSeriesArray",
    xLim: "axisLimitsObj",
    marks: "chartMarksArray",
  },
  footballField: { ranges: "chartRangesArray", xLim: "axisLimitsObj", marks: "chartMarksArray" },
  scatter: {
    series: "xySeriesArray",
    xLim: "axisLimitsObj",
    yLim: "axisLimitsObj",
    marks: "xyChartMarksArray",
  },
  bubble: {
    series: "bubbleSeriesArray",
    xLim: "axisLimitsObj",
    yLim: "axisLimitsObj",
    sizeMax: "f64",
    marks: "xyChartMarksArray",
  },
  xyLines: {
    series: "xySeriesArray",
    xLim: "axisLimitsObj",
    yLim: "axisLimitsObj",
    marks: "xyChartMarksArray",
  },
  pie: { slices: "pieSlicesArray" },
  donut: { slices: "pieSlicesArray" },
  sankey: { stages: "sankeyStagesArray", links: "sankeyLinksArray" },
  treemap: { items: "treemapItemsArray" },
  groupedTreemap: { groups: "treemapGroupsArray" },
};

const CHART_MARK_WALK_FIELDS: Readonly<
  Record<ChartMarkSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  referenceLine: { value: "f64" },
  categoryLine: {},
  band: { span: "bandSpanObj" },
  pointMarker: { value: "f64" },
  callout: { value: "f64" },
  growthArrow: { startValue: "f64", endValue: "f64" },
  lineOverlay: { values: "f64Array", axis: "lineOverlayAxisObj" },
};

const BAND_SPAN_WALK_FIELDS: Readonly<
  Record<BandSpanSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  value: { start: "f64", end: "f64" },
  category: {},
};

const LINE_OVERLAY_AXIS_WALK_FIELDS: Readonly<
  Record<LineOverlayAxisSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  primary: {},
  secondary: { yLim: "axisLimitsObj" },
};

const XY_CHART_MARK_WALK_FIELDS: Readonly<
  Record<XyChartMarkSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  referenceLine: { value: "f64" },
  band: { span: "xyBandSpanObj" },
  pointMarker: { x: "f64", y: "f64" },
  callout: { x: "f64", y: "f64" },
};

const XY_BAND_SPAN_WALK_FIELDS: Readonly<
  Record<XyBandSpanSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  x: { start: "f64", end: "f64" },
  y: { start: "f64", end: "f64" },
};

const CHART_SPEC_FIELD_MAP = buildTagFieldMap(CHART_SPEC_WALK_FIELDS);
const CHART_MARK_FIELD_MAP = buildTagFieldMap(CHART_MARK_WALK_FIELDS);
const BAND_SPAN_FIELD_MAP = buildTagFieldMap(BAND_SPAN_WALK_FIELDS);
const XY_CHART_MARK_FIELD_MAP = buildTagFieldMap(XY_CHART_MARK_WALK_FIELDS);
const XY_BAND_SPAN_FIELD_MAP = buildTagFieldMap(XY_BAND_SPAN_WALK_FIELDS);
const LINE_OVERLAY_AXIS_FIELD_MAP = buildTagFieldMap(LINE_OVERLAY_AXIS_WALK_FIELDS);

export function mapDense<T, U>(
  items: readonly T[],
  fn: (item: T | undefined, idx: number) => U,
): U[] {
  const out: U[] = [];
  for (let idx = 0; idx < items.length; idx += 1) {
    out.push(fn(items[idx], idx));
  }
  return out;
}

export function isPlainRecord(value: unknown): value is object {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return false;
  }
  const proto: unknown = Object.getPrototypeOf(value);
  if (proto === Object.prototype || proto === null) {
    return true;
  }
  if (typeof proto !== "object" || Object.getPrototypeOf(proto) !== null) {
    return false;
  }
  const ctorDesc = Object.getOwnPropertyDescriptor(proto, "constructor");
  if (ctorDesc === undefined || !("value" in ctorDesc) || typeof ctorDesc.value !== "function") {
    return false;
  }
  const protoDesc = Object.getOwnPropertyDescriptor(ctorDesc.value, "prototype");
  return protoDesc !== undefined && "value" in protoDesc && protoDesc.value === proto;
}

const BASE_DIR_OPTION_KEYS: ReadonlySet<string> = new Set(["baseDir"]);

export function keysOf<T extends object>(
  keys: Readonly<Record<keyof T, true>>,
): ReadonlySet<string> {
  return new Set(Object.keys(keys));
}

export function getOwnProperty(record: object, key: string): unknown {
  return Object.hasOwn(record, key) ? Reflect.get(record, key) : undefined;
}

export function assertAllowedKeys(
  record: object,
  allowedKeys: ReadonlySet<string>,
  context: string,
  astPath?: string,
): void {
  for (const key of Object.keys(record)) {
    if (!allowedKeys.has(key)) {
      const expected = [...allowedKeys].join(", ");
      if (astPath !== undefined) {
        const keyPath = formatPropertyPath(astPath, key);
        throw new F10Error(
          "INVALID_VALUE",
          `unknown property "${key}" in ${context} at \`${keyPath}\` (expected one of: ${expected})`,
          { astPath: keyPath },
        );
      }
      throw new F10Error(
        "INVALID_VALUE",
        `unknown property "${key}" in ${context} (expected one of: ${expected})`,
      );
    }
  }
}

export function assertPlainOptions(
  options: unknown,
  context: string,
  allowedKeys?: ReadonlySet<string>,
): object | undefined {
  if (options === undefined) {
    return undefined;
  }
  if (!isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", `${context} must be a plain object`);
  }
  if (allowedKeys !== undefined) {
    assertAllowedKeys(options, allowedKeys, context);
  }
  return options;
}

export function assertOptionalBaseDir(value: unknown): string | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (typeof value !== "string") {
    throw new F10Error("INVALID_VALUE", "baseDir option must be a string when provided");
  }
  if (value.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "baseDir option must not be empty or whitespace-only");
  }
  return value;
}

export function assertOptionalId(value: unknown, astPath = "id"): string | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (typeof value !== "string") {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${astPath}\`: expected string`, {
      astPath,
    });
  }
  return value;
}

export function parseBaseDirOptions(options: unknown, context: string): string | undefined {
  const validated = assertPlainOptions(options, context, BASE_DIR_OPTION_KEYS);
  return validated !== undefined
    ? assertOptionalBaseDir(getOwnProperty(validated, "baseDir"))
    : undefined;
}

function getOwnTypeTag(obj: object): string | undefined {
  if (!Object.prototype.propertyIsEnumerable.call(obj, "type")) {
    return undefined;
  }
  const tag: unknown = Reflect.get(obj, "type");
  return typeof tag === "string" ? tag : undefined;
}

export function assertObjectInput(value: unknown, astPath: string): asserts value is object {
  if (!isPlainRecord(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      astPath.length > 0
        ? `invalid value at \`${astPath}\`: expected object`
        : "invalid value: expected object",
      astPath.length > 0 ? { astPath } : undefined,
    );
  }
}

export function assertObjectWithKeys(
  value: unknown,
  allowedKeys: ReadonlySet<string>,
  context: string,
  astPath: string,
): asserts value is object {
  assertObjectInput(value, astPath);
  assertAllowedKeys(value, allowedKeys, context, astPath);
}

export function assertOptionalObjectWithKeys(
  value: unknown,
  allowedKeys: ReadonlySet<string>,
  context: string,
  astPath: string,
): asserts value is object | undefined {
  if (value === undefined) {
    return;
  }
  assertObjectWithKeys(value, allowedKeys, context, astPath);
}

export function assertArrayInput(
  value: unknown,
  astPath: string,
): asserts value is readonly unknown[] {
  if (!Array.isArray(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      astPath.length > 0
        ? `invalid value at \`${astPath}\`: expected array`
        : "invalid value: expected array",
      astPath.length > 0 ? { astPath } : undefined,
    );
  }
}

export function assertNeverTag(variant: never, astPath: string): never {
  let rawTag: unknown = variant;
  if (typeof variant === "object" && variant !== null) {
    try {
      rawTag = Reflect.get(variant, "type");
    } catch (err: unknown) {
      rawTag = `[unreadable: ${describeError(err)}]`;
    }
  }
  const typePath = joinAstPath(astPath, "type");
  throw new F10Error(
    "INVALID_VALUE",
    `unexpected variant at \`${typePath}\`: ${formatUnknownValue(rawTag)}`,
    {
      astPath: typePath,
    },
  );
}

/** @internal */
export function isControlCodePoint(cp: number): boolean {
  return cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f);
}

function formatPropertyPath(parent: string, key: string): string {
  if (SIMPLE_IDENTIFIER_RE.test(key)) {
    return parent.length === 0 ? key : `${parent}.${key}`;
  }
  return formatMapKey(parent, key);
}

function throwCycleError(astPath: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    astPath.length > 0 ? `cyclic reference at \`${astPath}\`` : "cyclic reference in document",
    astPath.length > 0 ? { astPath } : undefined,
  );
}

function enterObject(obj: object, astPath: string, seen: Set<object>): void {
  if (seen.has(obj)) {
    throwCycleError(astPath);
  }
  seen.add(obj);
}

export function withCycleGuard<T>(obj: object, astPath: string, seen: Set<object>, fn: () => T): T {
  enterObject(obj, astPath, seen);
  try {
    return fn();
  } finally {
    seen.delete(obj);
  }
}

export function withObjectCycleGuard<T>(
  obj: object,
  astPath: string,
  seen: Set<object>,
  fn: () => T,
): T {
  assertObjectInput(obj, astPath);
  return withCycleGuard(obj, astPath, seen, fn);
}

export function defineDataProperty(target: object, key: string, value: unknown): void {
  Object.defineProperty(target, key, {
    value,
    enumerable: true,
    writable: true,
    configurable: true,
  });
}

function arrayElementContext(ctx: WalkContext): WalkContext {
  switch (ctx) {
    case "pagesArray":
      return "pageObj";
    case "childItemsArray":
      return "childItemObj";
    case "connectorsArray":
      return "connectorObj";
    case "busBranchesArray":
      return "busBranchObj";
    case "connectorLabelsArray":
      return "connectorLabelObj";
    case "chartSeriesArray":
      return "chartSeriesObj";
    case "chartStepsArray":
      return "chartStepObj";
    case "chartRangesArray":
      return "chartRangeObj";
    case "xySeriesArray":
      return "xySeriesObj";
    case "xyPointsArray":
      return "xyPointObj";
    case "bubbleSeriesArray":
      return "bubbleSeriesObj";
    case "bubblePointsArray":
      return "bubblePointObj";
    case "pieSlicesArray":
      return "pieSliceObj";
    case "sankeyStagesArray":
      return "sankeyStageObj";
    case "sankeyNodesArray":
      return "sankeyNodeObj";
    case "sankeyLinksArray":
      return "sankeyLinkObj";
    case "treemapItemsArray":
      return "treemapItemObj";
    case "treemapGroupsArray":
      return "treemapGroupObj";
    case "chartMarksArray":
      return "chartMarkObj";
    case "xyChartMarksArray":
      return "xyChartMarkObj";
    case "f64Array":
      return "f64";
    case "root":
    case "themesMap":
    case "themeObj":
    case "themeSubMap":
    case "pageObj":
    case "nodeObj":
    case "childItemObj":
    case "connectorObj":
    case "busBranchObj":
    case "connectorLabelObj":
    case "chartSpecObj":
    case "axisLimitsObj":
    case "chartSeriesObj":
    case "chartStepObj":
    case "chartRangeObj":
    case "xySeriesObj":
    case "xyPointObj":
    case "bubbleSeriesObj":
    case "bubblePointObj":
    case "pieSliceObj":
    case "sankeyStageObj":
    case "sankeyNodeObj":
    case "sankeyLinkObj":
    case "treemapItemObj":
    case "treemapGroupObj":
    case "chartMarkObj":
    case "bandSpanObj":
    case "xyChartMarkObj":
    case "xyBandSpanObj":
    case "lineOverlayAxisObj":
    case "f64":
    case "normal":
      return "normal";
    default: {
      const unreachable: never = ctx;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected walk context: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}

type PathSegmentKind = "prop" | "mapKey" | "index";

interface LazyAstPath {
  readonly basePath: string;
  readonly kinds: PathSegmentKind[];
  readonly segments: (string | number)[];
}

function createLazyPath(basePath: string): LazyAstPath {
  return { basePath, kinds: [], segments: [] };
}

function pushPathSegment(path: LazyAstPath, kind: PathSegmentKind, segment: string | number): void {
  path.kinds.push(kind);
  path.segments.push(segment);
}

function popPathSegment(path: LazyAstPath): void {
  path.kinds.pop();
  path.segments.pop();
}

function formatLazyPath(path: LazyAstPath): string {
  let acc = path.basePath;
  for (let i = 0; i < path.kinds.length; i += 1) {
    const kind = path.kinds[i];
    const seg = path.segments[i];
    if (kind === "index" && typeof seg === "number") {
      acc = `${acc}[${seg}]`;
    } else if (kind === "mapKey" && typeof seg === "string") {
      acc = formatMapKey(acc, seg);
    } else if (kind === "prop" && typeof seg === "string") {
      acc = formatPropertyPath(acc, seg);
    }
  }
  return acc;
}

function segmentKindForContext(ctx: WalkContext): "prop" | "mapKey" {
  return ctx === "themesMap" || ctx === "themeSubMap" ? "mapKey" : "prop";
}

function nextWalkContext(obj: object, ctx: WalkContext, key: string): WalkContext {
  switch (ctx) {
    case "root":
      if (key === "themes") {
        return "themesMap";
      }
      if (key === "pages") {
        return "pagesArray";
      }
      return "normal";
    case "themesMap":
      return "themeObj";
    case "themeObj":
      if (key === "colors" || key === "fonts" || key === "textStyles" || key === "tableStyles") {
        return "themeSubMap";
      }
      return "normal";
    case "themeSubMap":
      return "normal";
    case "pageObj":
      if (getOwnTypeTag(obj) === "page" && key === "root") {
        return "nodeObj";
      }
      return "normal";
    case "nodeObj": {
      const nodeType = getOwnTypeTag(obj);
      if ((nodeType === "box" || nodeType === "diagram") && key === "child") {
        return "nodeObj";
      }
      if (nodeType === "diagram" && key === "connectors") {
        return "connectorsArray";
      }
      if (
        (nodeType === "stack" ||
          nodeType === "row" ||
          nodeType === "grid" ||
          nodeType === "layer") &&
        key === "children"
      ) {
        return "childItemsArray";
      }
      if (nodeType === "chart" && key === "spec") {
        return "chartSpecObj";
      }
      return "normal";
    }
    case "childItemObj":
      return key === "node" ? "nodeObj" : "normal";
    case "connectorObj":
      if (key === "labels") {
        return "connectorLabelsArray";
      }
      if (getOwnTypeTag(obj) === "bus" && key === "branches") {
        return "busBranchesArray";
      }
      return "normal";
    case "busBranchObj":
      return key === "labels" ? "connectorLabelsArray" : "normal";
    case "connectorLabelObj":
      return key === "node" ? "nodeObj" : "normal";
    case "chartSpecObj": {
      const chartType = getOwnTypeTag(obj);
      return chartType !== undefined
        ? (CHART_SPEC_FIELD_MAP.get(chartType)?.get(key) ?? "normal")
        : "normal";
    }
    case "axisLimitsObj":
      return key === "min" || key === "max" ? "f64" : "normal";
    case "chartSeriesObj":
      return key === "values" ? "f64Array" : "normal";
    case "chartStepObj":
      return key === "value" ? "f64" : "normal";
    case "chartRangeObj":
      return key === "low" || key === "high" || key === "midpoint" ? "f64" : "normal";
    case "xySeriesObj":
      return key === "points" ? "xyPointsArray" : "normal";
    case "xyPointObj":
      return key === "x" || key === "y" ? "f64" : "normal";
    case "bubbleSeriesObj":
      return key === "points" ? "bubblePointsArray" : "normal";
    case "bubblePointObj":
      return key === "x" || key === "y" || key === "size" ? "f64" : "normal";
    case "pieSliceObj":
      return key === "value" ? "f64" : "normal";
    case "sankeyStageObj":
      return key === "nodes" ? "sankeyNodesArray" : "normal";
    case "sankeyNodeObj":
      return key === "value" ? "f64" : "normal";
    case "sankeyLinkObj":
      return key === "value" ? "f64" : "normal";
    case "treemapItemObj":
      return key === "value" ? "f64" : "normal";
    case "treemapGroupObj":
      return key === "items" ? "treemapItemsArray" : "normal";
    case "chartMarkObj": {
      const markType = getOwnTypeTag(obj);
      return markType !== undefined
        ? (CHART_MARK_FIELD_MAP.get(markType)?.get(key) ?? "normal")
        : "normal";
    }
    case "bandSpanObj": {
      const spanType = getOwnTypeTag(obj);
      return spanType !== undefined
        ? (BAND_SPAN_FIELD_MAP.get(spanType)?.get(key) ?? "normal")
        : "normal";
    }
    case "xyChartMarkObj": {
      const markType = getOwnTypeTag(obj);
      return markType !== undefined
        ? (XY_CHART_MARK_FIELD_MAP.get(markType)?.get(key) ?? "normal")
        : "normal";
    }
    case "xyBandSpanObj": {
      const spanType = getOwnTypeTag(obj);
      return spanType !== undefined
        ? (XY_BAND_SPAN_FIELD_MAP.get(spanType)?.get(key) ?? "normal")
        : "normal";
    }
    case "lineOverlayAxisObj": {
      const axisType = getOwnTypeTag(obj);
      return axisType !== undefined
        ? (LINE_OVERLAY_AXIS_FIELD_MAP.get(axisType)?.get(key) ?? "normal")
        : "normal";
    }
    case "pagesArray":
    case "childItemsArray":
    case "connectorsArray":
    case "busBranchesArray":
    case "connectorLabelsArray":
    case "chartSeriesArray":
    case "chartStepsArray":
    case "chartRangesArray":
    case "xySeriesArray":
    case "xyPointsArray":
    case "bubbleSeriesArray":
    case "bubblePointsArray":
    case "pieSlicesArray":
    case "sankeyStagesArray":
    case "sankeyNodesArray":
    case "sankeyLinksArray":
    case "treemapItemsArray":
    case "treemapGroupsArray":
    case "chartMarksArray":
    case "xyChartMarksArray":
    case "f64Array":
    case "f64":
    case "normal":
      return "normal";
    default: {
      const unreachable: never = ctx;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected walk context: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}

function assertNoToJsonHook(target: object, path: LazyAstPath, ctx: WalkContext): void {
  let rawToJson: unknown;
  try {
    rawToJson = Reflect.get(target, "toJSON");
  } catch (err: unknown) {
    pushPathSegment(path, segmentKindForContext(ctx), "toJSON");
    const astPath = formatLazyPath(path);
    popPathSegment(path);
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: unreadable toJSON property (${describeError(err)})`,
      { astPath, cause: err },
    );
  }
  if (typeof rawToJson === "function") {
    pushPathSegment(path, segmentKindForContext(ctx), "toJSON");
    const astPath = formatLazyPath(path);
    popPathSegment(path);
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: function cannot be serialized to JSON`,
      { astPath },
    );
  }
}

function cloneFiniteRecord<T extends object>(
  obj: T,
  path: LazyAstPath,
  ctx: WalkContext,
  seen: Set<object>,
): T {
  if (!isPlainRecord(obj)) {
    assertObjectInput(obj, formatLazyPath(path));
  }
  if (seen.has(obj)) {
    throwCycleError(formatLazyPath(path));
  }
  seen.add(obj);
  try {
    assertNoToJsonHook(obj, path, ctx);
    const cloned: T = { ...obj };
    const kind = segmentKindForContext(ctx);
    for (const key of Object.keys(cloned)) {
      const entry: unknown = Reflect.get(cloned, key);
      if (entry === undefined) {
        Reflect.deleteProperty(cloned, key);
        continue;
      }
      const nextCtx = nextWalkContext(cloned, ctx, key);
      pushPathSegment(path, kind, key);
      const normalized = walkFiniteValue(entry, path, nextCtx, seen);
      popPathSegment(path);
      defineDataProperty(cloned, key, normalized);
    }
    return cloned;
  } finally {
    seen.delete(obj);
  }
}

function walkFiniteValue(
  value: unknown,
  path: LazyAstPath,
  ctx: WalkContext,
  seen: Set<object>,
): unknown {
  if (typeof value === "number") {
    if (ctx === "f64") {
      if (!Number.isFinite(value)) {
        return normalizeFiniteF64(value, formatLazyPath(path));
      }
      return value === 0 ? 0 : value;
    }
    if (!Number.isFinite(value) || !Number.isFinite(Math.fround(value))) {
      return normalizeFiniteNumber(value, formatLazyPath(path));
    }
    return value === 0 ? 0 : value;
  }
  if (value === null || typeof value === "boolean" || typeof value === "string") {
    return value;
  }
  if (typeof value === "bigint" || typeof value === "function" || typeof value === "symbol") {
    const astPath = formatLazyPath(path);
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: ${typeof value} cannot be serialized to JSON`,
      { astPath },
    );
  }
  if (Array.isArray(value)) {
    if (seen.has(value)) {
      throwCycleError(formatLazyPath(path));
    }
    seen.add(value);
    try {
      assertNoToJsonHook(value, path, ctx);
      const itemCtx = arrayElementContext(ctx);
      const out: unknown[] = [];
      for (let idx = 0; idx < value.length; idx += 1) {
        pushPathSegment(path, "index", idx);
        if (!Object.hasOwn(value, idx)) {
          const itemPath = formatLazyPath(path);
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${itemPath}\`: sparse array holes are not allowed`,
            { astPath: itemPath },
          );
        }
        const item: unknown = value[idx];
        if (item === undefined) {
          const itemPath = formatLazyPath(path);
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${itemPath}\`: undefined array elements are not allowed`,
            { astPath: itemPath },
          );
        }
        out.push(walkFiniteValue(item, path, itemCtx, seen));
        popPathSegment(path);
      }
      return out;
    } finally {
      seen.delete(value);
    }
  }
  if (typeof value === "object") {
    return cloneFiniteRecord(value, path, ctx, seen);
  }
  const astPath = formatLazyPath(path);
  throw new F10Error(
    "INVALID_VALUE",
    `invalid value at \`${astPath}\`: unsupported value type \`${typeof value}\``,
    { astPath },
  );
}

function validateFiniteRecord(
  obj: unknown,
  path: LazyAstPath,
  ctx: WalkContext,
  seen: Set<object>,
): void {
  if (!isPlainRecord(obj)) {
    assertObjectInput(obj, formatLazyPath(path));
  }
  if (seen.has(obj)) {
    throwCycleError(formatLazyPath(path));
  }
  seen.add(obj);
  try {
    assertNoToJsonHook(obj, path, ctx);
    const kind = segmentKindForContext(ctx);
    for (const key of Object.keys(obj)) {
      const entry: unknown = Reflect.get(obj, key);
      if (entry === undefined) {
        continue;
      }
      const nextCtx = nextWalkContext(obj, ctx, key);
      pushPathSegment(path, kind, key);
      validateFiniteValue(entry, path, nextCtx, seen);
      popPathSegment(path);
    }
  } finally {
    seen.delete(obj);
  }
}

function validateFiniteValue(
  value: unknown,
  path: LazyAstPath,
  ctx: WalkContext,
  seen: Set<object>,
): void {
  if (typeof value === "number") {
    if (ctx === "f64") {
      if (!Number.isFinite(value)) {
        normalizeFiniteF64(value, formatLazyPath(path));
      }
    } else if (!Number.isFinite(value) || !Number.isFinite(Math.fround(value))) {
      normalizeFiniteNumber(value, formatLazyPath(path));
    }
    return;
  }
  if (value === null || typeof value === "boolean" || typeof value === "string") {
    return;
  }
  if (typeof value === "bigint" || typeof value === "function" || typeof value === "symbol") {
    const astPath = formatLazyPath(path);
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: ${typeof value} cannot be serialized to JSON`,
      { astPath },
    );
  }
  if (Array.isArray(value)) {
    if (seen.has(value)) {
      throwCycleError(formatLazyPath(path));
    }
    seen.add(value);
    try {
      assertNoToJsonHook(value, path, ctx);
      const itemCtx = arrayElementContext(ctx);
      for (let idx = 0; idx < value.length; idx += 1) {
        pushPathSegment(path, "index", idx);
        if (!Object.hasOwn(value, idx)) {
          const itemPath = formatLazyPath(path);
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${itemPath}\`: sparse array holes are not allowed`,
            { astPath: itemPath },
          );
        }
        const item: unknown = value[idx];
        if (item === undefined) {
          const itemPath = formatLazyPath(path);
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${itemPath}\`: undefined array elements are not allowed`,
            { astPath: itemPath },
          );
        }
        validateFiniteValue(item, path, itemCtx, seen);
        popPathSegment(path);
      }
    } finally {
      seen.delete(value);
    }
    return;
  }
  if (typeof value === "object") {
    validateFiniteRecord(value, path, ctx, seen);
    return;
  }
  const astPath = formatLazyPath(path);
  throw new F10Error(
    "INVALID_VALUE",
    `invalid value at \`${astPath}\`: unsupported value type \`${typeof value}\``,
    { astPath },
  );
}

/**
 * Formats a map-indexed JSON AST path segment with deterministic escaping matching
 * `f10_core::compiler::format_map_key` 1:1 (e.g., `themes["light"]`).
 */
export function formatMapKey(parent: string, key: string): string {
  let out = `${parent}["`;
  for (const ch of key) {
    if (ch === '"') {
      out += '\\"';
    } else if (ch === "\\") {
      out += "\\\\";
    } else if (ch === "\n") {
      out += "\\n";
    } else if (ch === "\r") {
      out += "\\r";
    } else if (ch === "\t") {
      out += "\\t";
    } else {
      const cp = ch.codePointAt(0);
      if (cp !== undefined && isControlCodePoint(cp)) {
        out += `\\u${cp.toString(16).padStart(4, "0")}`;
      } else {
        out += ch;
      }
    }
  }
  out += '"]';
  return out;
}

/**
 * Verifies that `value` is a finite IEEE-754 `f32`-representable number and normalizes `-0` to `0`.
 */
export function normalizeFiniteNumber(value: number, astPath?: string): number {
  if (
    typeof value !== "number" ||
    !Number.isFinite(value) ||
    !Number.isFinite(Math.fround(value))
  ) {
    const reason =
      typeof value !== "number"
        ? `expected finite f32 number, got ${typeof value}`
        : Number.isNaN(value)
          ? "value (NaN) must be finite"
          : !Number.isFinite(value)
            ? `value (${String(value)}) must be finite`
            : `value (${String(value)}) overflows finite f32 range`;
    const message =
      astPath !== undefined
        ? `invalid value at \`${astPath}\`: ${reason}`
        : `invalid value: ${reason}`;
    throw new F10Error("INVALID_VALUE", message, astPath !== undefined ? { astPath } : undefined);
  }
  return value === 0 ? 0 : value;
}

/**
 * Verifies that `value` is a finite IEEE-754 `f64` number (without `f32` range rejection)
 * and normalizes `-0` to `0`.
 */
export function normalizeFiniteF64(value: number, astPath?: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    const reason =
      typeof value !== "number"
        ? `expected finite f64 number, got ${typeof value}`
        : Number.isNaN(value)
          ? "value (NaN) must be finite"
          : `value (${String(value)}) must be finite`;
    const message =
      astPath !== undefined
        ? `invalid value at \`${astPath}\`: ${reason}`
        : `invalid value: ${reason}`;
    throw new F10Error("INVALID_VALUE", message, astPath !== undefined ? { astPath } : undefined);
  }
  return value === 0 ? 0 : value;
}

// ---------------------------------------------------------------------------
// Focused sub-spec union normalizers used by builders, shorthands, and theme
// ---------------------------------------------------------------------------

export function joinAstPath(parent: string, segment: string): string {
  return parent.length === 0 ? segment : `${parent}.${segment}`;
}

const GRADIENT_POINT_KEYS = keysOf<GradientPointSpec>({ x: true, y: true });
const GRADIENT_STOP_KEYS = keysOf<GradientStopSpec>({ offset: true, color: true });
const LINEAR_GRADIENT_OPTIONS_KEYS = keysOf<Omit<LinearGradientFillSpec, "type">>({
  start: true,
  end: true,
  stops: true,
});
const LINEAR_GRADIENT_FILL_KEYS = keysOf<LinearGradientFillSpec>({
  type: true,
  start: true,
  end: true,
  stops: true,
});
const SOLID_FILL_KEYS = keysOf<SolidFillSpec>({ type: true, color: true });
const NONE_FILL_KEYS = keysOf<Extract<CellFillSpec, { readonly type: "none" }>>({ type: true });
const SINGLE_TABLE_BORDER_KEYS = keysOf<Extract<TableBorderSpec, { readonly type: "solid" }>>({
  type: true,
  weight: true,
  color: true,
});
const DOUBLE_TABLE_BORDER_KEYS = keysOf<Extract<TableBorderSpec, { readonly type: "double" }>>({
  type: true,
  weight: true,
  gap: true,
  color: true,
});
const AUTO_SLOT_SIZE_KEYS = keysOf<Extract<SlotSizeSpec, { readonly type: "auto" }>>({
  type: true,
});
const FLEX_SLOT_SIZE_KEYS = keysOf<Extract<SlotSizeSpec, { readonly type: "flex" }>>({
  type: true,
  weight: true,
});
const PT_TRACK_KEYS = keysOf<Extract<GridColumnTrackSpec, { readonly type: "pt" }>>({
  type: true,
  value: true,
});
const FR_TRACK_KEYS = keysOf<Extract<GridColumnTrackSpec, { readonly type: "fr" }>>({
  type: true,
  weight: true,
});
const AUTO_TRACK_KEYS = keysOf<Extract<GridRowTrackSpec, { readonly type: "auto" }>>({
  type: true,
});
const SPAN_STYLE_KEYS = keysOf<SpanStyleSpec>({
  textStyle: true,
  fontRole: true,
  size: true,
  weight: true,
  italic: true,
  letterSpacing: true,
  color: true,
  tnum: true,
});
const TEXT_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "text" }>>({
  type: true,
  text: true,
});
const RUNS_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "strong" }>>({
  type: true,
  runs: true,
});
const LINK_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "link" }>>({
  type: true,
  href: true,
  runs: true,
});
const SPAN_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "span" }>>({
  type: true,
  id: true,
  style: true,
  runs: true,
});
const TOKEN_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "pageNumber" }>>({
  type: true,
});
const PAGE_REF_INLINE_KEYS = keysOf<Extract<InlineSpec, { readonly type: "pageRef" }>>({
  type: true,
  targetId: true,
});
const SIZE_MARKER_KEYS = keysOf<Extract<ListMarkerSpec, { readonly type: "disc" }>>({
  type: true,
  size: true,
});
const DASH_MARKER_KEYS = keysOf<Extract<ListMarkerSpec, { readonly type: "dash" }>>({
  type: true,
  width: true,
  thickness: true,
});
const NUMBER_MARKER_KEYS = keysOf<Extract<ListMarkerSpec, { readonly type: "number" }>>({
  type: true,
  start: true,
  suffix: true,
});

function normalizeGradientPoint(
  point: GradientPointSpec,
  astPath: string,
  seen: Set<object>,
): GradientPointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => {
    assertAllowedKeys(point, GRADIENT_POINT_KEYS, "gradient point", astPath);
    return {
      x: normalizeFiniteNumber(point.x, `${astPath}.x`),
      y: normalizeFiniteNumber(point.y, `${astPath}.y`),
    };
  });
}

export function normalizeLinearGradient(
  fill: Omit<LinearGradientFillSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
  mode: "options" | "spec" = "options",
): LinearGradientFillSpec {
  return withObjectCycleGuard(fill, astPath, seen, () => {
    assertAllowedKeys(
      fill,
      mode === "spec" ? LINEAR_GRADIENT_FILL_KEYS : LINEAR_GRADIENT_OPTIONS_KEYS,
      "linearGradient",
      astPath,
    );
    const start = normalizeGradientPoint(fill.start, joinAstPath(astPath, "start"), seen);
    const end = normalizeGradientPoint(fill.end, joinAstPath(astPath, "end"), seen);
    const stopsPath = joinAstPath(astPath, "stops");
    assertArrayInput(fill.stops, stopsPath);
    const stops: GradientStopSpec[] = withCycleGuard(fill.stops, stopsPath, seen, () =>
      mapDense(fill.stops, (stop, idx) => {
        const stopPath = `${stopsPath}[${idx}]`;
        if (stop === undefined) {
          throw new F10Error("INVALID_VALUE", `invalid value at \`${stopPath}\`: expected object`, {
            astPath: stopPath,
          });
        }
        return withObjectCycleGuard(stop, stopPath, seen, () => {
          assertAllowedKeys(stop, GRADIENT_STOP_KEYS, "gradient stop", stopPath);
          return {
            offset: normalizeFiniteNumber(stop.offset, `${stopPath}.offset`),
            color: stop.color,
          };
        });
      }),
    );
    return {
      type: "linearGradient",
      start,
      end,
      stops,
    };
  });
}

export function normalizeFillSpec(
  fill: FillSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): FillSpec {
  assertObjectInput(fill, astPath);
  switch (fill.type) {
    case "solid":
      return withObjectCycleGuard(fill, astPath, seen, () => {
        assertAllowedKeys(fill, SOLID_FILL_KEYS, "solid fill", astPath);
        return {
          type: "solid",
          color: fill.color,
        };
      });
    case "linearGradient":
      return normalizeLinearGradient(fill, astPath, seen, "spec");
    default:
      return assertNeverTag(fill, astPath);
  }
}

export function normalizeCellFillSpec(
  fill: CellFillSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): CellFillSpec {
  assertObjectInput(fill, astPath);
  switch (fill.type) {
    case "none":
      return withObjectCycleGuard(fill, astPath, seen, () => {
        assertAllowedKeys(fill, NONE_FILL_KEYS, "none fill", astPath);
        return { type: "none" };
      });
    case "solid":
      return withObjectCycleGuard(fill, astPath, seen, () => {
        assertAllowedKeys(fill, SOLID_FILL_KEYS, "solid fill", astPath);
        return {
          type: "solid",
          color: fill.color,
        };
      });
    case "linearGradient":
      return normalizeLinearGradient(fill, astPath, seen, "spec");
    default:
      return assertNeverTag(fill, astPath);
  }
}

export function normalizeTableBorderSpec(
  border: TableBorderSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): TableBorderSpec {
  assertObjectInput(border, astPath);
  switch (border.type) {
    case "solid":
      return withObjectCycleGuard(border, astPath, seen, () => {
        assertAllowedKeys(border, SINGLE_TABLE_BORDER_KEYS, "solid border", astPath);
        return {
          type: "solid",
          weight: normalizeFiniteNumber(border.weight, joinAstPath(astPath, "weight")),
          color: border.color,
        };
      });
    case "dashed":
      return withObjectCycleGuard(border, astPath, seen, () => {
        assertAllowedKeys(border, SINGLE_TABLE_BORDER_KEYS, "dashed border", astPath);
        return {
          type: "dashed",
          weight: normalizeFiniteNumber(border.weight, joinAstPath(astPath, "weight")),
          color: border.color,
        };
      });
    case "dotted":
      return withObjectCycleGuard(border, astPath, seen, () => {
        assertAllowedKeys(border, SINGLE_TABLE_BORDER_KEYS, "dotted border", astPath);
        return {
          type: "dotted",
          weight: normalizeFiniteNumber(border.weight, joinAstPath(astPath, "weight")),
          color: border.color,
        };
      });
    case "double":
      return withObjectCycleGuard(border, astPath, seen, () => {
        assertAllowedKeys(border, DOUBLE_TABLE_BORDER_KEYS, "double border", astPath);
        return {
          type: "double",
          weight: normalizeFiniteNumber(border.weight, joinAstPath(astPath, "weight")),
          gap: normalizeFiniteNumber(border.gap, joinAstPath(astPath, "gap")),
          color: border.color,
        };
      });
    default:
      return assertNeverTag(border, astPath);
  }
}

export function normalizeSlotSize(
  size: SlotSizeSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): SlotSizeSpec {
  assertObjectInput(size, astPath);
  switch (size.type) {
    case "auto":
      return withObjectCycleGuard(size, astPath, seen, () => {
        assertAllowedKeys(size, AUTO_SLOT_SIZE_KEYS, "auto slot size", astPath);
        return { type: "auto" };
      });
    case "flex":
      return withObjectCycleGuard(size, astPath, seen, () => {
        assertAllowedKeys(size, FLEX_SLOT_SIZE_KEYS, "flex slot size", astPath);
        return {
          type: "flex",
          weight: normalizeFiniteNumber(size.weight, joinAstPath(astPath, "weight")),
        };
      });
    default:
      return assertNeverTag(size, astPath);
  }
}

export function normalizeGridColumnTrack(
  track: GridColumnTrackSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): GridColumnTrackSpec {
  assertObjectInput(track, astPath);
  switch (track.type) {
    case "pt":
      return withObjectCycleGuard(track, astPath, seen, () => {
        assertAllowedKeys(track, PT_TRACK_KEYS, "pt track", astPath);
        return {
          type: "pt",
          value: normalizeFiniteNumber(track.value, joinAstPath(astPath, "value")),
        };
      });
    case "fr":
      return withObjectCycleGuard(track, astPath, seen, () => {
        assertAllowedKeys(track, FR_TRACK_KEYS, "fr track", astPath);
        return {
          type: "fr",
          weight: normalizeFiniteNumber(track.weight, joinAstPath(astPath, "weight")),
        };
      });
    default:
      return assertNeverTag(track, astPath);
  }
}

export function normalizeGridRowTrack(
  track: GridRowTrackSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): GridRowTrackSpec {
  assertObjectInput(track, astPath);
  switch (track.type) {
    case "pt":
      return withObjectCycleGuard(track, astPath, seen, () => {
        assertAllowedKeys(track, PT_TRACK_KEYS, "pt track", astPath);
        return {
          type: "pt",
          value: normalizeFiniteNumber(track.value, joinAstPath(astPath, "value")),
        };
      });
    case "fr":
      return withObjectCycleGuard(track, astPath, seen, () => {
        assertAllowedKeys(track, FR_TRACK_KEYS, "fr track", astPath);
        return {
          type: "fr",
          weight: normalizeFiniteNumber(track.weight, joinAstPath(astPath, "weight")),
        };
      });
    case "auto":
      return withObjectCycleGuard(track, astPath, seen, () => {
        assertAllowedKeys(track, AUTO_TRACK_KEYS, "auto track", astPath);
        return { type: "auto" };
      });
    default:
      return assertNeverTag(track, astPath);
  }
}

export function normalizeSpanStyle(
  style: SpanStyleSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): SpanStyleSpec {
  return withObjectCycleGuard(style, astPath, seen, () => {
    assertAllowedKeys(style, SPAN_STYLE_KEYS, "span style", astPath);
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
    if (style.textStyle !== undefined) out.textStyle = style.textStyle;
    if (style.fontRole !== undefined) out.fontRole = style.fontRole;
    if (style.size !== undefined) {
      out.size = normalizeFiniteNumber(style.size, joinAstPath(astPath, "size"));
    }
    if (style.weight !== undefined) {
      out.weight = normalizeFiniteNumber(style.weight, joinAstPath(astPath, "weight"));
    }
    if (style.italic !== undefined) out.italic = style.italic;
    if (style.letterSpacing !== undefined) {
      out.letterSpacing = normalizeFiniteNumber(
        style.letterSpacing,
        joinAstPath(astPath, "letterSpacing"),
      );
    }
    if (style.color !== undefined) out.color = style.color;
    if (style.tnum !== undefined) out.tnum = style.tnum;
    return out;
  });
}

function normalizeInlines(
  runs: readonly InlineSpec[],
  runsPath: string,
  seen: Set<object>,
): readonly InlineSpec[] {
  assertArrayInput(runs, runsPath);
  return withCycleGuard(runs, runsPath, seen, () =>
    mapDense(runs, (run, idx) => {
      const entryPath = `${runsPath}[${idx}]`;
      if (run === undefined) {
        throw new F10Error("INVALID_VALUE", `invalid value at \`${entryPath}\`: expected object`, {
          astPath: entryPath,
        });
      }
      return normalizeInline(run, entryPath, seen);
    }),
  );
}

export function normalizeInline(
  run: InlineSpec,
  runPath: string,
  seen: Set<object> = new Set(),
): InlineSpec {
  assertObjectInput(run, runPath);
  switch (run.type) {
    case "text":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, TEXT_INLINE_KEYS, "text inline", runPath);
        return {
          type: "text",
          text: run.text,
        };
      });
    case "strong":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, RUNS_INLINE_KEYS, "strong inline", runPath);
        return {
          type: "strong",
          runs: normalizeInlines(run.runs, joinAstPath(runPath, "runs"), seen),
        };
      });
    case "emph":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, RUNS_INLINE_KEYS, "emph inline", runPath);
        return {
          type: "emph",
          runs: normalizeInlines(run.runs, joinAstPath(runPath, "runs"), seen),
        };
      });
    case "sup":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, RUNS_INLINE_KEYS, "sup inline", runPath);
        return {
          type: "sup",
          runs: normalizeInlines(run.runs, joinAstPath(runPath, "runs"), seen),
        };
      });
    case "link":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, LINK_INLINE_KEYS, "link inline", runPath);
        return {
          type: "link",
          href: run.href,
          runs: normalizeInlines(run.runs, joinAstPath(runPath, "runs"), seen),
        };
      });
    case "span":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, SPAN_INLINE_KEYS, "span inline", runPath);
        const id = assertOptionalId(getOwnProperty(run, "id"), joinAstPath(runPath, "id"));
        const style =
          Object.hasOwn(run, "style") && run.style !== undefined
            ? normalizeSpanStyle(run.style, joinAstPath(runPath, "style"), seen)
            : undefined;
        return {
          type: "span",
          ...(id !== undefined ? { id } : {}),
          ...(style !== undefined ? { style } : {}),
          runs: normalizeInlines(run.runs, joinAstPath(runPath, "runs"), seen),
        };
      });
    case "pageNumber":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, TOKEN_INLINE_KEYS, "pageNumber inline", runPath);
        return { type: "pageNumber" };
      });
    case "totalPages":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, TOKEN_INLINE_KEYS, "totalPages inline", runPath);
        return { type: "totalPages" };
      });
    case "pageRef":
      return withObjectCycleGuard(run, runPath, seen, () => {
        assertAllowedKeys(run, PAGE_REF_INLINE_KEYS, "pageRef inline", runPath);
        return {
          type: "pageRef",
          targetId: run.targetId,
        };
      });
    default:
      return assertNeverTag(run, runPath);
  }
}

export function normalizeListMarker(
  marker: ListMarkerSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): ListMarkerSpec {
  assertObjectInput(marker, astPath);
  switch (marker.type) {
    case "disc":
      return withObjectCycleGuard(marker, astPath, seen, () => {
        assertAllowedKeys(marker, SIZE_MARKER_KEYS, "disc marker", astPath);
        return {
          type: "disc",
          size: normalizeFiniteNumber(marker.size, joinAstPath(astPath, "size")),
        };
      });
    case "square":
      return withObjectCycleGuard(marker, astPath, seen, () => {
        assertAllowedKeys(marker, SIZE_MARKER_KEYS, "square marker", astPath);
        return {
          type: "square",
          size: normalizeFiniteNumber(marker.size, joinAstPath(astPath, "size")),
        };
      });
    case "dash":
      return withObjectCycleGuard(marker, astPath, seen, () => {
        assertAllowedKeys(marker, DASH_MARKER_KEYS, "dash marker", astPath);
        return {
          type: "dash",
          width: normalizeFiniteNumber(marker.width, joinAstPath(astPath, "width")),
          thickness: normalizeFiniteNumber(marker.thickness, joinAstPath(astPath, "thickness")),
        };
      });
    case "number":
      return withObjectCycleGuard(marker, astPath, seen, () => {
        assertAllowedKeys(marker, NUMBER_MARKER_KEYS, "number marker", astPath);
        const out: { type: "number"; start?: number; suffix?: string } = { type: "number" };
        if (marker.start !== undefined) {
          out.start = normalizeFiniteNumber(marker.start, joinAstPath(astPath, "start"));
        }
        if (marker.suffix !== undefined) out.suffix = marker.suffix;
        return out;
      });
    default:
      return assertNeverTag(marker, astPath);
  }
}

export function normalizeTableColumnWidth(
  width: TableColumnWidthSpec,
  astPath: string,
  seen: Set<object> = new Set(),
): TableColumnWidthSpec {
  assertObjectInput(width, astPath);
  switch (width.type) {
    case "auto":
      return withObjectCycleGuard(width, astPath, seen, () => {
        assertAllowedKeys(width, AUTO_TRACK_KEYS, "auto column width", astPath);
        return { type: "auto" };
      });
    case "pt":
      return withObjectCycleGuard(width, astPath, seen, () => {
        assertAllowedKeys(width, PT_TRACK_KEYS, "pt column width", astPath);
        return {
          type: "pt",
          value: normalizeFiniteNumber(width.value, joinAstPath(astPath, "value")),
        };
      });
    case "fr":
      return withObjectCycleGuard(width, astPath, seen, () => {
        assertAllowedKeys(width, FR_TRACK_KEYS, "fr column width", astPath);
        return {
          type: "fr",
          weight: normalizeFiniteNumber(width.weight, joinAstPath(astPath, "weight")),
        };
      });
    default:
      return assertNeverTag(width, astPath);
  }
}

export function normalizeThemeSpec(
  theme: ThemeSpec,
  themePath: string,
  seen: Set<object> = new Set(),
): ThemeSpec {
  return cloneFiniteRecord(theme, createLazyPath(themePath), "themeObj", seen);
}

/**
 * Validates that every numeric value across `spec` (including unknown properties) is finite—
 * accepting IEEE-754 `f64` values strictly on canonical chart data/limit/mark-value fields and
 * enforcing finite `f32` everywhere else—rejects non-JSON values (`bigint`, `function`, `symbol`)
 * and cyclic references, and returns a fresh deep-cloned `DocumentSpec` with `-0` normalized to
 * `+0` and `undefined` own properties omitted.
 */
export function assertFiniteDocumentSpec(spec: DocumentSpec): DocumentSpec {
  return cloneFiniteRecord(spec, createLazyPath(""), "root", new Set());
}

/**
 * Internal zero-clone document finiteness validator and canonical JSON serializer accepting
 * untyped plain object inputs from runtime/CLI boundaries.
 */
export function serializeDocumentValue(spec: unknown): string {
  validateFiniteRecord(spec, createLazyPath(""), "root", new Set());
  let json: string | undefined;
  try {
    json = JSON.stringify(spec);
  } catch (err: unknown) {
    throw new F10Error(
      "INVALID_VALUE",
      `failed to serialize DocumentSpec JSON: ${describeError(err)}`,
      { cause: err },
    );
  }
  if (typeof json !== "string") {
    throw new F10Error("INVALID_VALUE", "failed to serialize DocumentSpec JSON");
  }
  return json;
}

/**
 * Validates finiteness across `spec` via a read-only walk (without cloning the AST) and returns
 * deterministic canonical JSON guaranteed free of JS `NaN`/`±Infinity` -> `null` corruption.
 */
export function serializeDocumentSpec(spec: DocumentSpec): string {
  return serializeDocumentValue(spec);
}

function isBoxedNumber(val: object): boolean {
  if (Array.isArray(val)) {
    return false;
  }
  if (
    isPlainRecord(val) &&
    !(Symbol.toStringTag in val) &&
    Object.prototype.toString.call(val) !== "[object Number]"
  ) {
    return false;
  }
  try {
    Number.prototype.valueOf.call(val);
    return true;
  } catch {
    return false;
  }
}

/**
 * Single-pass JSON serializer that rejects non-finite JS numbers (including boxed `Number`
 * instances and nested values returned by `toJSON()`) via `onNonFinite(num, astPath)` while
 * preserving exact AST path attribution and evaluating getters / `toJSON()` hooks strictly once.
 *
 * @internal
 */
export function serializeFiniteJson(
  value: unknown,
  context: string,
  onNonFinite: (num: number, astPath: string) => never,
): string {
  const holderPaths = new WeakMap<object, string>();
  try {
    const json = JSON.stringify(
      value,
      function (this: unknown, key: string, val: unknown): unknown {
        let currentPath: string;
        if (typeof this === "object" && this !== null && holderPaths.has(this)) {
          const parentPath = holderPaths.get(this) ?? "";
          currentPath = Array.isArray(this)
            ? `${parentPath}[${key}]`
            : formatPropertyPath(parentPath, key);
        } else {
          currentPath = key === "" ? "" : formatPropertyPath("", key);
        }

        if (typeof val === "number") {
          if (!Number.isFinite(val)) {
            onNonFinite(val, currentPath);
          }
          return val;
        }

        if (typeof val === "object" && val !== null) {
          if (isBoxedNumber(val)) {
            const coerced = Number(val);
            if (!Number.isFinite(coerced)) {
              onNonFinite(coerced, currentPath);
            }
            return coerced;
          }
          holderPaths.set(val, currentPath);
        }

        return val;
      },
    );
    if (typeof json !== "string") {
      throw new F10Error("INVALID_JSON", `failed to serialize ${context} JSON`);
    }
    return json;
  } catch (err: unknown) {
    if (isF10Error(err)) {
      throw err;
    }
    throw new F10Error("INVALID_JSON", `failed to serialize ${context} JSON`, { cause: err });
  }
}
