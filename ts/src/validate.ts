import { F10Error } from "./errors.js";
import type {
  AxisLimitsSpec,
  BandSpanSpec,
  BarSeriesSpec,
  CellFillSpec,
  ChartLegendLoc,
  ChartMarkSpec,
  ChartMarkerShape,
  ChartSpec,
  DocumentSpec,
  EndLabelMode,
  FillSpec,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GradientPointSpec,
  GradientStopSpec,
  GridColumnTrackSpec,
  GridRowTrackSpec,
  GroupedBarsSpec,
  GroupedHorizontalBarsSpec,
  HorizontalBarsSpec,
  InlineSpec,
  LinearGradientFillSpec,
  LineSeriesSpec,
  ListMarkerSpec,
  MarkLabelPlacement,
  MultiScenarioLinesSpec,
  SeriesMarker,
  SlotSizeSpec,
  SpanStyleSpec,
  StackedTimelineBarsSpec,
  StrokeStyle,
  TableBorderSpec,
  TableColumnWidthSpec,
  ThemeSpec,
  TimelineBarsSpec,
  ValueDomainMode,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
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
  | "chartMarksArray"
  | "chartMarkObj"
  | "bandSpanObj"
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
  footballField: { ranges: "chartRangesArray", xLim: "axisLimitsObj", marks: "chartMarksArray" },
};

const CHART_MARK_WALK_FIELDS: Readonly<
  Record<ChartMarkSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  referenceLine: { value: "f64" },
  band: { span: "bandSpanObj" },
  pointMarker: { value: "f64" },
  callout: { value: "f64" },
};

const BAND_SPAN_WALK_FIELDS: Readonly<
  Record<BandSpanSpec["type"], Readonly<Record<string, WalkContext>>>
> = {
  value: { start: "f64", end: "f64" },
  category: {},
};

const CHART_SPEC_FIELD_MAP = buildTagFieldMap(CHART_SPEC_WALK_FIELDS);
const CHART_MARK_FIELD_MAP = buildTagFieldMap(CHART_MARK_WALK_FIELDS);
const BAND_SPAN_FIELD_MAP = buildTagFieldMap(BAND_SPAN_WALK_FIELDS);

function mapDense<T, U>(items: readonly T[], fn: (item: T | undefined, idx: number) => U): U[] {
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

function assertArrayInput(value: unknown, astPath: string): asserts value is readonly unknown[] {
  if (!Array.isArray(value)) {
    throw new F10Error("INVALID_VALUE", `invalid value at \`${astPath}\`: expected array`, {
      astPath,
    });
  }
}

function assertNeverTag(variant: never, astPath: string): never {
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

function withCycleGuard<T>(obj: object, astPath: string, seen: Set<object>, fn: () => T): T {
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
    case "chartMarksArray":
      return "chartMarkObj";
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
    case "chartMarkObj":
    case "bandSpanObj":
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
    case "pagesArray":
    case "childItemsArray":
    case "chartSeriesArray":
    case "chartStepsArray":
    case "chartRangesArray":
    case "chartMarksArray":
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

function joinAstPath(parent: string, segment: string): string {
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
    const valuesPath = joinAstPath(astPath, "values");
    assertArrayInput(series.values, valuesPath);
    const values = withCycleGuard(series.values, valuesPath, seen, () =>
      mapDense(series.values, (val, idx) =>
        val === null ? null : normalizeDenseF64(val, `${valuesPath}[${idx}]`),
      ),
    );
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
  if (spec.legendLoc !== undefined) out.legendLoc = spec.legendLoc;
  if (spec.legendNcol !== undefined) {
    out.legendNcol = normalizeFiniteNumber(spec.legendNcol, joinAstPath(astPath, "legendNcol"));
  }
  if (spec.marks !== undefined) {
    const marks = normalizeDenseObjectArray(
      spec.marks,
      joinAstPath(astPath, "marks"),
      seen,
      normalizeChartMark,
    );
    if (marks.length > 0) {
      out.marks = marks;
    }
  }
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
      highlightIndex?: number;
      barColor?: string;
      highlightColor?: string;
      barLabel?: string;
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

    if (spec.highlightIndex !== undefined) {
      out.highlightIndex = normalizeFiniteNumber(
        spec.highlightIndex,
        joinAstPath(astPath, "highlightIndex"),
      );
    }
    if (spec.barColor !== undefined) out.barColor = spec.barColor;
    if (spec.highlightColor !== undefined) out.highlightColor = spec.highlightColor;
    if (spec.barLabel !== undefined) out.barLabel = spec.barLabel;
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
    case "varianceBridge":
      return normalizeVarianceBridgeSpec(spec, astPath, seen);
    case "horizontalBars":
      return normalizeHorizontalBarsSpec(spec, astPath, seen);
    case "groupedHorizontalBars":
      return normalizeGroupedHorizontalBarsSpec(spec, astPath, seen);
    case "footballField":
      return normalizeFootballFieldSpec(spec, astPath, seen);
    default:
      return assertNeverTag(spec, astPath);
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
