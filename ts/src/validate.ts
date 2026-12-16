import { F10Error } from "./errors.js";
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
  | "chartSpecObj"
  | "axisLimitsObj"
  | "chartSeriesArray"
  | "chartSeriesObj"
  | "chartStepsArray"
  | "chartStepObj"
  | "chartRangesArray"
  | "chartRangeObj"
  | "scatterSeriesArray"
  | "scatterSeriesObj"
  | "scatterPointsArray"
  | "scatterPointObj"
  | "bubbleSeriesArray"
  | "bubbleSeriesObj"
  | "bubblePointsArray"
  | "bubblePointObj"
  | "pieSlicesArray"
  | "pieSliceObj"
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
    series: "scatterSeriesArray",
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
  pie: { slices: "pieSlicesArray" },
  donut: { slices: "pieSlicesArray" },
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
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function getOwnTypeTag(obj: object): string | undefined {
  if (!Object.hasOwn(obj, "type")) {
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

export function assertArrayInput(
  value: unknown,
  astPath: string,
): asserts value is readonly unknown[] {
  if (!Array.isArray(value)) {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${astPath}\`: expected array`, {
      astPath,
    });
  }
}

export function assertNeverTag(variant: never, astPath: string): never {
  const rawTag: unknown =
    typeof variant === "object" && variant !== null ? Reflect.get(variant, "type") : variant;
  const typePath = joinAstPath(astPath, "type");
  throw new F10Error("INVALID_VALUE", `unexpected variant at \`${typePath}\`: ${String(rawTag)}`, {
    astPath: typePath,
  });
}

function isControlCodePoint(cp: number): boolean {
  return cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f);
}

function formatPropertyPath(parent: string, key: string): string {
  if (SIMPLE_IDENTIFIER_RE.test(key)) {
    return parent.length === 0 ? key : `${parent}.${key}`;
  }
  return formatMapKey(parent, key);
}

function enterObject(obj: object, astPath: string, seen: Set<object>): void {
  if (seen.has(obj)) {
    throw new F10Error(
      "INVALID_VALUE",
      astPath.length > 0 ? `cyclic reference at \`${astPath}\`` : "cyclic reference in document",
      astPath.length > 0 ? { astPath } : undefined,
    );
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
    case "chartSeriesArray":
      return "chartSeriesObj";
    case "chartStepsArray":
      return "chartStepObj";
    case "chartRangesArray":
      return "chartRangeObj";
    case "scatterSeriesArray":
      return "scatterSeriesObj";
    case "scatterPointsArray":
      return "scatterPointObj";
    case "bubbleSeriesArray":
      return "bubbleSeriesObj";
    case "bubblePointsArray":
      return "bubblePointObj";
    case "pieSlicesArray":
      return "pieSliceObj";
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
    case "chartSpecObj":
    case "axisLimitsObj":
    case "chartSeriesObj":
    case "chartStepObj":
    case "chartRangeObj":
    case "scatterSeriesObj":
    case "scatterPointObj":
    case "bubbleSeriesObj":
    case "bubblePointObj":
    case "pieSliceObj":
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
      throw new F10Error("INVALID_VALUE", `unexpected walk context: ${String(unreachable)}`);
    }
  }
}

function nextWalkStep(
  obj: object,
  parentPath: string,
  ctx: WalkContext,
  key: string,
): { readonly astPath: string; readonly ctx: WalkContext } {
  switch (ctx) {
    case "root":
      if (key === "themes") {
        return { astPath: "themes", ctx: "themesMap" };
      }
      if (key === "pages") {
        return { astPath: "pages", ctx: "pagesArray" };
      }
      return { astPath: formatPropertyPath("", key), ctx: "normal" };
    case "themesMap":
      return { astPath: formatMapKey(parentPath, key), ctx: "themeObj" };
    case "themeObj":
      if (key === "colors" || key === "fonts" || key === "textStyles" || key === "tableStyles") {
        return { astPath: `${parentPath}.${key}`, ctx: "themeSubMap" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "themeSubMap":
      return { astPath: formatMapKey(parentPath, key), ctx: "normal" };
    case "pageObj":
      if (getOwnTypeTag(obj) === "page" && key === "root") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "nodeObj" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "nodeObj": {
      const nodeType = getOwnTypeTag(obj);
      if (nodeType === "box" && key === "child") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "nodeObj" };
      }
      if (
        (nodeType === "stack" ||
          nodeType === "row" ||
          nodeType === "grid" ||
          nodeType === "layer") &&
        key === "children"
      ) {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "childItemsArray" };
      }
      if (nodeType === "chart" && key === "spec") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "chartSpecObj" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    }
    case "childItemObj":
      if (key === "node") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "nodeObj" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "chartSpecObj": {
      const chartType = getOwnTypeTag(obj);
      const nextCtx =
        chartType !== undefined
          ? (CHART_SPEC_FIELD_MAP.get(chartType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "axisLimitsObj":
      if (key === "min" || key === "max") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "chartSeriesObj":
      if (key === "values") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64Array" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "chartStepObj":
      if (key === "value") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "chartRangeObj":
      if (key === "low" || key === "high" || key === "midpoint") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "scatterSeriesObj":
      if (key === "points") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "scatterPointsArray" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "scatterPointObj":
      if (key === "x" || key === "y") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "bubbleSeriesObj":
      if (key === "points") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "bubblePointsArray" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "bubblePointObj":
      if (key === "x" || key === "y" || key === "size") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "pieSliceObj":
      if (key === "value") {
        return { astPath: formatPropertyPath(parentPath, key), ctx: "f64" };
      }
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    case "chartMarkObj": {
      const markType = getOwnTypeTag(obj);
      const nextCtx =
        markType !== undefined
          ? (CHART_MARK_FIELD_MAP.get(markType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "bandSpanObj": {
      const spanType = getOwnTypeTag(obj);
      const nextCtx =
        spanType !== undefined
          ? (BAND_SPAN_FIELD_MAP.get(spanType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "xyChartMarkObj": {
      const markType = getOwnTypeTag(obj);
      const nextCtx =
        markType !== undefined
          ? (XY_CHART_MARK_FIELD_MAP.get(markType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "xyBandSpanObj": {
      const spanType = getOwnTypeTag(obj);
      const nextCtx =
        spanType !== undefined
          ? (XY_BAND_SPAN_FIELD_MAP.get(spanType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "lineOverlayAxisObj": {
      const axisType = getOwnTypeTag(obj);
      const nextCtx =
        axisType !== undefined
          ? (LINE_OVERLAY_AXIS_FIELD_MAP.get(axisType)?.get(key) ?? "normal")
          : "normal";
      return { astPath: formatPropertyPath(parentPath, key), ctx: nextCtx };
    }
    case "pagesArray":
    case "childItemsArray":
    case "chartSeriesArray":
    case "chartStepsArray":
    case "chartRangesArray":
    case "scatterSeriesArray":
    case "scatterPointsArray":
    case "bubbleSeriesArray":
    case "bubblePointsArray":
    case "pieSlicesArray":
    case "chartMarksArray":
    case "xyChartMarksArray":
    case "f64Array":
    case "f64":
    case "normal":
      return { astPath: formatPropertyPath(parentPath, key), ctx: "normal" };
    default: {
      const unreachable: never = ctx;
      throw new F10Error("INVALID_VALUE", `unexpected walk context: ${String(unreachable)}`);
    }
  }
}

function cloneFiniteRecord<T extends object>(
  obj: T,
  astPath: string,
  ctx: WalkContext,
  seen: Set<object>,
): T {
  return withObjectCycleGuard(obj, astPath, seen, () => {
    const cloned: T = { ...obj };
    for (const [key, entry] of Object.entries(cloned)) {
      if (entry === undefined) {
        Reflect.deleteProperty(cloned, key);
        continue;
      }
      const next = nextWalkStep(cloned, astPath, ctx, key);
      const normalized = walkFiniteValue(entry, next.astPath, next.ctx, seen);
      defineDataProperty(cloned, key, normalized);
    }
    return cloned;
  });
}

function walkFiniteValue(
  value: unknown,
  astPath: string,
  ctx: WalkContext,
  seen: Set<object>,
): unknown {
  if (typeof value === "number") {
    return ctx === "f64"
      ? normalizeFiniteF64(value, astPath)
      : normalizeFiniteNumber(value, astPath);
  }
  if (
    value === null ||
    value === undefined ||
    typeof value === "boolean" ||
    typeof value === "string"
  ) {
    return value;
  }
  if (typeof value === "bigint" || typeof value === "function" || typeof value === "symbol") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: ${typeof value} cannot be serialized to JSON`,
      { astPath },
    );
  }
  if (Array.isArray(value)) {
    const itemCtx = arrayElementContext(ctx);
    return withCycleGuard(value, astPath, seen, () => {
      const out: unknown[] = [];
      for (let idx = 0; idx < value.length; idx += 1) {
        const itemPath = `${astPath}[${idx}]`;
        if (!Object.hasOwn(value, idx)) {
          throw new F10Error(
            "INVALID_VALUE",
            `invalid value at \`${itemPath}\`: sparse array holes are not allowed`,
            { astPath: itemPath },
          );
        }
        out.push(walkFiniteValue(value[idx], itemPath, itemCtx, seen));
      }
      return out;
    });
  }
  if (typeof value === "object") {
    return cloneFiniteRecord(value, astPath, ctx, seen);
  }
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

function normalizeGradientPoint(
  point: GradientPointSpec,
  astPath: string,
  seen: Set<object>,
): GradientPointSpec {
  return withObjectCycleGuard(point, astPath, seen, () => ({
    x: normalizeFiniteNumber(point.x, `${astPath}.x`),
    y: normalizeFiniteNumber(point.y, `${astPath}.y`),
  }));
}

export function normalizeLinearGradient(
  fill: Omit<LinearGradientFillSpec, "type">,
  astPath: string,
  seen: Set<object> = new Set(),
): LinearGradientFillSpec {
  return withObjectCycleGuard(fill, astPath, seen, () => {
    const start = normalizeGradientPoint(fill.start, joinAstPath(astPath, "start"), seen);
    const end = normalizeGradientPoint(fill.end, joinAstPath(astPath, "end"), seen);
    const stopsPath = joinAstPath(astPath, "stops");
    assertArrayInput(fill.stops, stopsPath);
    const stops: GradientStopSpec[] = fill.stops.map((stop, idx) => {
      const stopPath = `${stopsPath}[${idx}]`;
      return withObjectCycleGuard(stop, stopPath, seen, () => ({
        offset: normalizeFiniteNumber(stop.offset, `${stopPath}.offset`),
        color: stop.color,
      }));
    });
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
      return withObjectCycleGuard(fill, astPath, seen, () => ({
        type: "solid",
        color: fill.color,
      }));
    case "linearGradient":
      return normalizeLinearGradient(fill, astPath, seen);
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
      return withObjectCycleGuard(fill, astPath, seen, () => ({ type: "none" }));
    case "solid":
      return withObjectCycleGuard(fill, astPath, seen, () => ({
        type: "solid",
        color: fill.color,
      }));
    case "linearGradient":
      return normalizeLinearGradient(fill, astPath, seen);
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
      return withObjectCycleGuard(border, astPath, seen, () => ({
        type: "solid",
        weight: normalizeFiniteNumber(border.weight, `${astPath}.weight`),
        color: border.color,
      }));
    case "dashed":
      return withObjectCycleGuard(border, astPath, seen, () => ({
        type: "dashed",
        weight: normalizeFiniteNumber(border.weight, `${astPath}.weight`),
        color: border.color,
      }));
    case "dotted":
      return withObjectCycleGuard(border, astPath, seen, () => ({
        type: "dotted",
        weight: normalizeFiniteNumber(border.weight, `${astPath}.weight`),
        color: border.color,
      }));
    case "double":
      return withObjectCycleGuard(border, astPath, seen, () => ({
        type: "double",
        weight: normalizeFiniteNumber(border.weight, `${astPath}.weight`),
        gap: normalizeFiniteNumber(border.gap, `${astPath}.gap`),
        color: border.color,
      }));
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
      return withObjectCycleGuard(size, astPath, seen, () => ({ type: "auto" }));
    case "flex":
      return withObjectCycleGuard(size, astPath, seen, () => ({
        type: "flex",
        weight: normalizeFiniteNumber(size.weight, `${astPath}.weight`),
      }));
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
      return withObjectCycleGuard(track, astPath, seen, () => ({
        type: "pt",
        value: normalizeFiniteNumber(track.value, `${astPath}.value`),
      }));
    case "fr":
      return withObjectCycleGuard(track, astPath, seen, () => ({
        type: "fr",
        weight: normalizeFiniteNumber(track.weight, `${astPath}.weight`),
      }));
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
      return withObjectCycleGuard(track, astPath, seen, () => ({
        type: "pt",
        value: normalizeFiniteNumber(track.value, `${astPath}.value`),
      }));
    case "fr":
      return withObjectCycleGuard(track, astPath, seen, () => ({
        type: "fr",
        weight: normalizeFiniteNumber(track.weight, `${astPath}.weight`),
      }));
    case "auto":
      return withObjectCycleGuard(track, astPath, seen, () => ({ type: "auto" }));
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
    if (style.size !== undefined) out.size = normalizeFiniteNumber(style.size, `${astPath}.size`);
    if (style.weight !== undefined) {
      out.weight = normalizeFiniteNumber(style.weight, `${astPath}.weight`);
    }
    if (style.italic !== undefined) out.italic = style.italic;
    if (style.letterSpacing !== undefined) {
      out.letterSpacing = normalizeFiniteNumber(style.letterSpacing, `${astPath}.letterSpacing`);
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
  return runs.map((run, idx) => normalizeInline(run, `${runsPath}[${idx}]`, seen));
}

export function normalizeInline(
  run: InlineSpec,
  runPath: string,
  seen: Set<object> = new Set(),
): InlineSpec {
  assertObjectInput(run, runPath);
  switch (run.type) {
    case "text":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "text",
        text: run.text,
      }));
    case "strong":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "strong",
        runs: normalizeInlines(run.runs, `${runPath}.runs`, seen),
      }));
    case "emph":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "emph",
        runs: normalizeInlines(run.runs, `${runPath}.runs`, seen),
      }));
    case "sup":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "sup",
        runs: normalizeInlines(run.runs, `${runPath}.runs`, seen),
      }));
    case "link":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "link",
        href: run.href,
        runs: normalizeInlines(run.runs, `${runPath}.runs`, seen),
      }));
    case "span":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "span",
        style: normalizeSpanStyle(run.style, `${runPath}.style`, seen),
        runs: normalizeInlines(run.runs, `${runPath}.runs`, seen),
      }));
    case "pageNumber":
      return withObjectCycleGuard(run, runPath, seen, () => ({ type: "pageNumber" }));
    case "totalPages":
      return withObjectCycleGuard(run, runPath, seen, () => ({ type: "totalPages" }));
    case "pageRef":
      return withObjectCycleGuard(run, runPath, seen, () => ({
        type: "pageRef",
        targetId: run.targetId,
      }));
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
      return withObjectCycleGuard(marker, astPath, seen, () => ({
        type: "disc",
        size: normalizeFiniteNumber(marker.size, `${astPath}.size`),
      }));
    case "square":
      return withObjectCycleGuard(marker, astPath, seen, () => ({
        type: "square",
        size: normalizeFiniteNumber(marker.size, `${astPath}.size`),
      }));
    case "dash":
      return withObjectCycleGuard(marker, astPath, seen, () => ({
        type: "dash",
        width: normalizeFiniteNumber(marker.width, `${astPath}.width`),
        thickness: normalizeFiniteNumber(marker.thickness, `${astPath}.thickness`),
      }));
    case "number":
      return withObjectCycleGuard(marker, astPath, seen, () => {
        const out: { type: "number"; start?: number; suffix?: string } = { type: "number" };
        if (marker.start !== undefined) {
          out.start = normalizeFiniteNumber(marker.start, `${astPath}.start`);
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
      return withObjectCycleGuard(width, astPath, seen, () => ({ type: "auto" }));
    case "pt":
      return withObjectCycleGuard(width, astPath, seen, () => ({
        type: "pt",
        value: normalizeFiniteNumber(width.value, `${astPath}.value`),
      }));
    case "fr":
      return withObjectCycleGuard(width, astPath, seen, () => ({
        type: "fr",
        weight: normalizeFiniteNumber(width.weight, `${astPath}.weight`),
      }));
    default:
      return assertNeverTag(width, astPath);
  }
}

export function normalizeThemeSpec(
  theme: ThemeSpec,
  themePath: string,
  seen: Set<object> = new Set(),
): ThemeSpec {
  return cloneFiniteRecord(theme, themePath, "themeObj", seen);
}

/**
 * Validates that every numeric value across `spec` (including unknown properties) is finite—
 * accepting IEEE-754 `f64` values strictly on canonical chart data/limit/mark-value fields and
 * enforcing finite `f32` everywhere else—rejects non-JSON values (`bigint`, `function`, `symbol`)
 * and cyclic references, and returns a fresh deep-cloned `DocumentSpec` with `-0` normalized to
 * `+0` and `undefined` own properties omitted.
 */
export function assertFiniteDocumentSpec(spec: DocumentSpec): DocumentSpec {
  return cloneFiniteRecord(spec, "", "root", new Set());
}

/**
 * Validates finiteness across `spec` and returns deterministic canonical JSON guaranteed
 * free of JS `NaN`/`±Infinity` -> `null` corruption.
 */
export function serializeDocumentSpec(spec: DocumentSpec): string {
  const normalized = assertFiniteDocumentSpec(spec);
  return JSON.stringify(normalized);
}
