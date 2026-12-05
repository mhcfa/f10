import {
  F10Error,
  autoSlot,
  box,
  flex,
  fr,
  grid,
  gridItem,
  normalizeFiniteNumber,
  spring,
  stack,
  text,
  vSpacer,
} from "f10";
import type {
  BoxStrokeSpec,
  EdgesInput,
  EdgesSpec,
  FillInput,
  FlexChildInput,
  FlexItemSpec,
  GridItemSpec,
  InlineSpec,
  InlinesInput,
  Maybe,
  NodeSpec,
  StrokeSideSpec,
  StrokeStyle,
} from "f10";

import {
  applyFinancialTextRules,
  assertNever,
  assertNonEmptyInlines,
  assertNonEmptyString,
  assertPlainRecord,
  compactMaybe,
  formatUnknown,
  getOwnOption,
  getOwnProp,
  isInlineSpecCandidate,
  isNodeSpecCandidate,
  isPlainRecord,
  isReadonlyArray,
  upper,
} from "./text.js";
import { resolveScopedSurfaceFill } from "./tokens.js";
import type { ConsultingFormatProfile, GridDividers, GridFlow, GridSpanInput } from "./tokens.js";

const MAX_GRID_DIMENSION = 64;
const SPAN_STRING_RE = /^([1-9]\d*)x([1-9]\d*)$/;
const SPAN_OBJECT_KEYS: ReadonlySet<string> = new Set(["colSpan", "rowSpan"]);

interface ResolvedSpan {
  readonly colSpan: number;
  readonly rowSpan: number;
}

export interface HairlineOptions {
  readonly weight?: number;
  readonly color?: string;
  readonly style?: StrokeStyle;
}

export interface SlideGridOptions {
  readonly cols?: number;
  readonly rows?: number;
  readonly flow?: GridFlow;
  readonly dividers?: GridDividers;
  readonly hairline?: HairlineOptions;
  readonly label?: string;
}

export interface ModuleOptions {
  readonly span?: GridSpanInput;
  readonly col?: number;
  readonly row?: number;
  readonly tag?: string;
  readonly title?: InlinesInput;
  readonly subtitle?: InlinesInput;
  readonly footer?: InlinesInput | NodeSpec;
  readonly gap?: number;
  readonly fill?: FillInput;
  readonly theme?: string;
  readonly padding?: EdgesInput;
  readonly label?: string;
}

export interface GridModule {
  readonly type: "consultingModule";
  readonly span?: ResolvedSpan;
  readonly col?: number;
  readonly row?: number;
  readonly tag?: string;
  readonly title?: readonly InlineSpec[];
  readonly subtitle?: readonly InlineSpec[];
  readonly footer?: readonly InlineSpec[] | NodeSpec;
  readonly gap?: number;
  readonly fill?: FillInput;
  readonly theme?: string;
  readonly padding?: EdgesInput;
  readonly label?: string;
  readonly body: readonly FlexItemSpec[];
}

interface PlacedModule {
  readonly index: number;
  readonly modId: number;
  readonly mod: GridModule;
  readonly col: number;
  readonly row: number;
  readonly colSpan: number;
  readonly rowSpan: number;
}

function parsePositiveInt(value: unknown, astPath: string, label: string): number {
  if (typeof value !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} at \`${astPath}\`: expected positive integer`,
      { astPath },
    );
  }
  const finite = normalizeFiniteNumber(value, astPath);
  if (!Number.isSafeInteger(finite) || finite < 1) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} (${String(finite)}) at \`${astPath}\`: expected safe integer >= 1`,
      { astPath },
    );
  }
  return finite;
}

function parseGridDimension(value: unknown, astPath: string, name: string): number {
  const n = parsePositiveInt(value, astPath, `grid \`${name}\``);
  if (n > MAX_GRID_DIMENSION) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid grid \`${name}\` (${String(n)}) at \`${astPath}\`: expected integer in 1..=${String(MAX_GRID_DIMENSION)}`,
      { astPath },
    );
  }
  return n;
}

function parseNonNegativeInt(value: unknown, astPath: string, label: string): number {
  if (typeof value !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} at \`${astPath}\`: expected non-negative integer`,
      { astPath },
    );
  }
  const finite = normalizeFiniteNumber(value, astPath);
  if (!Number.isSafeInteger(finite) || finite < 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid ${label} (${String(finite)}) at \`${astPath}\`: expected safe integer >= 0`,
      { astPath },
    );
  }
  return finite;
}

function parseGridSpan(raw: unknown, astPath: string): ResolvedSpan {
  if (typeof raw === "string") {
    const match = SPAN_STRING_RE.exec(raw);
    if (match === null) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid module span \`${raw}\` at \`${astPath}\`: expected "WxH" with positive integers`,
        { astPath },
      );
    }
    const colSpan = Number(match[1]);
    const rowSpan = Number(match[2]);
    if (!Number.isSafeInteger(colSpan) || !Number.isSafeInteger(rowSpan)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid module span \`${raw}\` at \`${astPath}\`: span dimensions exceed safe integer range`,
        { astPath },
      );
    }
    return Object.freeze({ colSpan, rowSpan });
  }
  if (isPlainRecord(raw)) {
    for (const key of Object.keys(raw)) {
      if (!SPAN_OBJECT_KEYS.has(key)) {
        const keyPath = `${astPath}.${key}`;
        throw new F10Error("INVALID_VALUE", `unknown span key \`${key}\` at \`${keyPath}\``, {
          astPath: keyPath,
        });
      }
    }
    return Object.freeze({
      colSpan: parsePositiveInt(getOwnProp(raw, "colSpan"), `${astPath}.colSpan`, "colSpan"),
      rowSpan: parsePositiveInt(getOwnProp(raw, "rowSpan"), `${astPath}.rowSpan`, "rowSpan"),
    });
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid module span at \`${astPath}\`: expected "WxH" string or { colSpan, rowSpan }`,
    { astPath },
  );
}

function parseGridFlow(value: unknown): GridFlow {
  if (value === "row" || value === "col") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid grid flow \`${formatUnknown(value)}\`: expected "row" | "col"`,
    {
      astPath: "flow",
    },
  );
}

function parseGridDividers(value: unknown): GridDividers {
  if (value === "both" || value === "vertical" || value === "horizontal" || value === "none") {
    return value;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `invalid grid dividers \`${formatUnknown(value)}\`: expected "both" | "vertical" | "horizontal" | "none"`,
    { astPath: "dividers" },
  );
}

function isStrokeStyle(value: unknown): value is StrokeStyle {
  return value === "solid" || value === "dashed" || value === "dotted";
}

function resolveHairlineSide(
  hairline: HairlineOptions | undefined,
  profile: ConsultingFormatProfile,
): StrokeSideSpec {
  if (hairline === undefined) {
    return { weight: profile.hairlineWeight, color: "borderLight" };
  }
  const obj = assertPlainRecord(hairline, "hairline");
  const rawWeight = getOwnProp(obj, "weight");
  const rawColor = getOwnProp(obj, "color");
  const rawStyle = getOwnProp(obj, "style");

  let weight = profile.hairlineWeight;
  if (rawWeight !== undefined) {
    if (typeof rawWeight !== "number") {
      throw new F10Error(
        "INVALID_VALUE",
        "invalid hairline weight at `hairline.weight`: expected positive finite number",
        { astPath: "hairline.weight" },
      );
    }
    weight = normalizeFiniteNumber(rawWeight, "hairline.weight");
    if (weight <= 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid hairline weight (${String(weight)}) at \`hairline.weight\`: must be > 0`,
        { astPath: "hairline.weight" },
      );
    }
  }

  const color =
    rawColor !== undefined ? assertNonEmptyString(rawColor, "hairline.color") : "borderLight";

  if (rawStyle !== undefined) {
    if (!isStrokeStyle(rawStyle)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid hairline style \`${formatUnknown(rawStyle)}\` at \`hairline.style\`: expected "solid" | "dashed" | "dotted"`,
        { astPath: "hairline.style" },
      );
    }
    return { weight, color, style: rawStyle };
  }

  return { weight, color };
}

function parseModuleGap(raw: unknown, astPath: string): number {
  if (typeof raw !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid module gap at \`${astPath}\`: expected number >= 0`,
      {
        astPath,
      },
    );
  }
  const gap = normalizeFiniteNumber(raw, astPath);
  if (gap < 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid module gap (${String(gap)}) at \`${astPath}\`: must be >= 0`,
      { astPath },
    );
  }
  return gap;
}

function isFlexItemSpec(item: FlexChildInput): item is FlexItemSpec {
  return Object.hasOwn(item, "node");
}

function normalizeFlexBodyItem(item: FlexChildInput, astPath: string): FlexItemSpec {
  if (!isPlainRecord(item)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid module body child at \`${astPath}\`: expected NodeSpec or FlexItemSpec`,
      { astPath },
    );
  }
  if (isFlexItemSpec(item)) {
    const rawNode = getOwnProp(item, "node");
    if (!isPlainRecord(rawNode) || typeof getOwnProp(rawNode, "type") !== "string") {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid module body slot node at \`${astPath}.node\`: expected NodeSpec object`,
        { astPath: `${astPath}.node` },
      );
    }
    const rawSize = getOwnProp(item, "size");
    if (rawSize === undefined) {
      return autoSlot(item.node);
    }
    if (!isPlainRecord(rawSize)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid slot size at \`${astPath}.size\`: expected { type: "auto" } or { type: "flex", weight }`,
        { astPath: `${astPath}.size` },
      );
    }
    const sizeType = getOwnProp(rawSize, "type");
    if (sizeType === "auto") {
      return autoSlot(item.node);
    }
    if (sizeType === "flex") {
      const rawWeight = getOwnProp(rawSize, "weight");
      if (typeof rawWeight !== "number") {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid flex weight at \`${astPath}.size.weight\`: expected finite number`,
          { astPath: `${astPath}.size.weight` },
        );
      }
      return flex(normalizeFiniteNumber(rawWeight, `${astPath}.size.weight`), item.node);
    }
    throw new F10Error(
      "INVALID_VALUE",
      `unexpected slot size variant at \`${astPath}.size.type\`: ${formatUnknown(sizeType)}`,
      { astPath: `${astPath}.size.type` },
    );
  }
  if (typeof getOwnProp(item, "type") !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid module body child at \`${astPath}\`: expected NodeSpec or FlexItemSpec`,
      { astPath },
    );
  }
  return autoSlot(item);
}

function isReadonlyFlexArray(
  body: Maybe<FlexChildInput> | readonly Maybe<FlexChildInput>[],
): body is readonly Maybe<FlexChildInput>[] {
  return Array.isArray(body);
}

function normalizeModuleBody(
  body: Maybe<FlexChildInput> | readonly Maybe<FlexChildInput>[] | undefined,
): readonly FlexItemSpec[] {
  if (body === undefined || body === null || body === false) {
    return Object.freeze([]);
  }
  if (isReadonlyFlexArray(body)) {
    const compacted = compactMaybe(body);
    return Object.freeze(
      compacted.map((item, idx) => normalizeFlexBodyItem(item, `body[${String(idx)}]`)),
    );
  }
  return Object.freeze([normalizeFlexBodyItem(body, "body")]);
}

function isInlineSpecArray(
  value: readonly InlineSpec[] | NodeSpec,
): value is readonly InlineSpec[] {
  return Array.isArray(value);
}

function validateModuleFooter(raw: unknown, astPath: string): readonly InlineSpec[] | NodeSpec {
  if (isPlainRecord(raw)) {
    if (isNodeSpecCandidate(raw)) {
      return raw;
    }
    if (!isInlineSpecCandidate(raw)) {
      const tag = getOwnProp(raw, "type");
      if (tag !== undefined) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid module footer type \`${formatUnknown(tag)}\` at \`${astPath}.type\`: expected InlineSpec or core NodeSpec`,
          { astPath: `${astPath}.type` },
        );
      }
      throw new F10Error(
        "INVALID_VALUE",
        `invalid module footer at \`${astPath}\`: expected InlinesInput or core NodeSpec`,
        { astPath },
      );
    }
  }
  return assertNonEmptyInlines(raw, astPath);
}

/**
 * Defines a grid cell module for `slideGrid` with optional 0-based pinning, open `WxH` span,
 * header/footer chrome, scoped `theme`/`fill`, and open `f10` flex-child body slots.
 */
export function module(
  options: ModuleOptions,
  body?: Maybe<FlexChildInput> | readonly Maybe<FlexChildInput>[],
): GridModule {
  assertPlainRecord(options, "module");
  const rawSpan = getOwnProp(options, "span");
  const rawCol = getOwnProp(options, "col");
  const rawRow = getOwnProp(options, "row");
  const rawTag = getOwnProp(options, "tag");
  const rawTitle = getOwnProp(options, "title");
  const rawSubtitle = getOwnProp(options, "subtitle");
  const rawFooter = getOwnProp(options, "footer");
  const rawGap = getOwnProp(options, "gap");

  const span = rawSpan !== undefined ? parseGridSpan(rawSpan, "span") : undefined;
  const col = rawCol !== undefined ? parseNonNegativeInt(rawCol, "col", "col") : undefined;
  const row = rawRow !== undefined ? parseNonNegativeInt(rawRow, "row", "row") : undefined;
  const tag = rawTag !== undefined ? assertNonEmptyString(rawTag, "tag") : undefined;
  const title = rawTitle !== undefined ? assertNonEmptyInlines(rawTitle, "title") : undefined;
  const subtitle =
    rawSubtitle !== undefined ? assertNonEmptyInlines(rawSubtitle, "subtitle") : undefined;
  const footer = rawFooter !== undefined ? validateModuleFooter(rawFooter, "footer") : undefined;
  const gap = rawGap !== undefined ? parseModuleGap(rawGap, "gap") : undefined;

  const fill = getOwnOption(options, "fill");
  const theme = getOwnOption(options, "theme");
  const padding = getOwnOption(options, "padding");
  const label = getOwnOption(options, "label");

  return Object.freeze({
    type: "consultingModule" as const,
    ...(span !== undefined ? { span } : {}),
    ...(col !== undefined ? { col } : {}),
    ...(row !== undefined ? { row } : {}),
    ...(tag !== undefined ? { tag } : {}),
    ...(title !== undefined ? { title } : {}),
    ...(subtitle !== undefined ? { subtitle } : {}),
    ...(footer !== undefined ? { footer } : {}),
    ...(gap !== undefined ? { gap } : {}),
    ...(fill !== undefined ? { fill } : {}),
    ...(theme !== undefined ? { theme } : {}),
    ...(padding !== undefined ? { padding } : {}),
    ...(label !== undefined ? { label } : {}),
    body: normalizeModuleBody(body),
  });
}

function cellAt(cells: readonly number[], cols: number, r: number, c: number): number {
  return cells[r * cols + c] ?? 0;
}

function canPlace(
  cells: readonly number[],
  cols: number,
  rows: number,
  col: number,
  row: number,
  colSpan: number,
  rowSpan: number,
): boolean {
  if (col < 0 || row < 0 || col + colSpan > cols || row + rowSpan > rows) {
    return false;
  }
  for (let rr = row; rr < row + rowSpan; rr += 1) {
    for (let cc = col; cc < col + colSpan; cc += 1) {
      if (cellAt(cells, cols, rr, cc) !== 0) {
        return false;
      }
    }
  }
  return true;
}

function markOccupied(
  cells: number[],
  cols: number,
  col: number,
  row: number,
  colSpan: number,
  rowSpan: number,
  modId: number,
): void {
  for (let rr = row; rr < row + rowSpan; rr += 1) {
    for (let cc = col; cc < col + colSpan; cc += 1) {
      cells[rr * cols + cc] = modId;
    }
  }
}

function findAvailablePosition(
  cells: readonly number[],
  cols: number,
  rows: number,
  flow: GridFlow,
  colSpan: number,
  rowSpan: number,
  pinnedCol: number | undefined,
  pinnedRow: number | undefined,
): { readonly col: number; readonly row: number } | undefined {
  const maxCol = cols - colSpan;
  const maxRow = rows - rowSpan;

  switch (flow) {
    case "row":
      for (let r = 0; r <= maxRow; r += 1) {
        if (pinnedRow !== undefined && r !== pinnedRow) {
          continue;
        }
        for (let c = 0; c <= maxCol; c += 1) {
          if (pinnedCol !== undefined && c !== pinnedCol) {
            continue;
          }
          if (canPlace(cells, cols, rows, c, r, colSpan, rowSpan)) {
            return { col: c, row: r };
          }
        }
      }
      return undefined;
    case "col":
      for (let c = 0; c <= maxCol; c += 1) {
        if (pinnedCol !== undefined && c !== pinnedCol) {
          continue;
        }
        for (let r = 0; r <= maxRow; r += 1) {
          if (pinnedRow !== undefined && r !== pinnedRow) {
            continue;
          }
          if (canPlace(cells, cols, rows, c, r, colSpan, rowSpan)) {
            return { col: c, row: r };
          }
        }
      }
      return undefined;
    default:
      return assertNever(flow, "grid flow", "flow");
  }
}

interface NeighborFlags {
  readonly hasLeft: boolean;
  readonly hasRight: boolean;
  readonly hasTop: boolean;
  readonly hasBottom: boolean;
}

function detectNeighbors(
  cells: readonly number[],
  cols: number,
  rows: number,
  placed: PlacedModule,
): NeighborFlags {
  const { col, row, colSpan, rowSpan, modId } = placed;

  let hasLeft = false;
  if (col > 0) {
    for (let r = row; r < row + rowSpan; r += 1) {
      const n = cellAt(cells, cols, r, col - 1);
      if (n > 0 && n !== modId) {
        hasLeft = true;
        break;
      }
    }
  }

  let hasRight = false;
  const rightCol = col + colSpan;
  if (rightCol < cols) {
    for (let r = row; r < row + rowSpan; r += 1) {
      const n = cellAt(cells, cols, r, rightCol);
      if (n > 0 && n !== modId) {
        hasRight = true;
        break;
      }
    }
  }

  let hasTop = false;
  if (row > 0) {
    for (let c = col; c < col + colSpan; c += 1) {
      const n = cellAt(cells, cols, row - 1, c);
      if (n > 0 && n !== modId) {
        hasTop = true;
        break;
      }
    }
  }

  let hasBottom = false;
  const bottomRow = row + rowSpan;
  if (bottomRow < rows) {
    for (let c = col; c < col + colSpan; c += 1) {
      const n = cellAt(cells, cols, bottomRow, c);
      if (n > 0 && n !== modId) {
        hasBottom = true;
        break;
      }
    }
  }

  return { hasLeft, hasRight, hasTop, hasBottom };
}

function buildModuleContent(
  mod: GridModule,
  profile: ConsultingFormatProfile,
): NodeSpec | undefined {
  const children: FlexChildInput[] = [];

  if (mod.tag !== undefined) {
    children.push(text("tracker", applyFinancialTextRules(upper(mod.tag))));
    if (mod.title !== undefined) {
      children.push(vSpacer(profile.gaps.exhibitHeader));
    } else if (mod.subtitle !== undefined) {
      children.push(vSpacer(profile.gaps.moduleTitleToSubtitle));
    } else if (mod.body.length > 0) {
      children.push(vSpacer(profile.gaps.moduleTitleToBody));
    }
  }

  if (mod.title !== undefined) {
    children.push(text("moduleTitle", mod.title));
    if (mod.subtitle !== undefined) {
      children.push(vSpacer(profile.gaps.moduleTitleToSubtitle));
    } else if (mod.body.length > 0) {
      children.push(vSpacer(profile.gaps.moduleTitleToBody));
    }
  }

  if (mod.subtitle !== undefined) {
    children.push(text("subtitle", mod.subtitle));
    if (mod.body.length > 0) {
      children.push(vSpacer(profile.gaps.subtitleToBody));
    }
  }

  const bodyGap = mod.gap ?? profile.gaps.moduleBody;
  for (let idx = 0; idx < mod.body.length; idx += 1) {
    const item = mod.body[idx];
    if (item === undefined) {
      continue;
    }
    if (idx > 0 && bodyGap > 0) {
      children.push(vSpacer(bodyGap));
    }
    children.push(item);
  }

  if (mod.footer !== undefined) {
    const hasFlexBody = mod.body.some((item) => item.size?.type === "flex");
    if (children.length > 0) {
      children.push(vSpacer(profile.cardFooterMinGap));
    }
    if (!hasFlexBody) {
      children.push(spring(1));
    }
    const footerNode = isInlineSpecArray(mod.footer) ? text("cardFooter", mod.footer) : mod.footer;
    children.push(
      box(
        {
          padding: { top: profile.insets.cardFooterTop, right: 0, bottom: 0, left: 0 },
          stroke: { top: { weight: 0.5, color: "borderStrong" } },
          align: "stretch",
        },
        footerNode,
      ),
    );
  }

  if (children.length === 0) {
    return undefined;
  }

  return stack({ align: "stretch" }, children);
}

function buildCellStroke(
  neighbors: NeighborFlags,
  dividers: GridDividers,
  hairlineSide: StrokeSideSpec,
): BoxStrokeSpec | undefined {
  const showV = dividers === "both" || dividers === "vertical";
  const showH = dividers === "both" || dividers === "horizontal";
  const right = showV && neighbors.hasRight ? hairlineSide : undefined;
  const bottom = showH && neighbors.hasBottom ? hairlineSide : undefined;
  if (right === undefined && bottom === undefined) {
    return undefined;
  }
  return {
    ...(right !== undefined ? { right } : {}),
    ...(bottom !== undefined ? { bottom } : {}),
  };
}

function buildDefaultInsets(
  neighbors: NeighborFlags,
  isBottomEdge: boolean,
  profile: ConsultingFormatProfile,
): EdgesSpec {
  return {
    top: neighbors.hasTop ? profile.dividedInsetY : profile.edgeTop,
    right: neighbors.hasRight ? profile.dividedInsetX : profile.edgeRight,
    bottom: neighbors.hasBottom
      ? profile.dividedInsetY
      : isBottomEdge
        ? profile.floorInset
        : profile.edgeBottom,
    left: neighbors.hasLeft ? profile.dividedInsetX : profile.edgeLeft,
  };
}

function isModulesArray(
  value: SlideGridOptions | readonly Maybe<GridModule>[],
): value is readonly Maybe<GridModule>[] {
  return Array.isArray(value);
}

export function slideGrid(
  profile: ConsultingFormatProfile,
  optionsOrModules: SlideGridOptions | readonly Maybe<GridModule>[],
  maybeModules?: readonly Maybe<GridModule>[],
): NodeSpec {
  const modulesOnly = isModulesArray(optionsOrModules);
  const options: SlideGridOptions = modulesOnly ? {} : optionsOrModules;
  if (!modulesOnly) {
    assertPlainRecord(options, "slideGrid");
  }

  const rawModules = modulesOnly ? optionsOrModules : maybeModules;
  if (!isReadonlyArray(rawModules)) {
    throw new F10Error("INVALID_VALUE", "invalid slideGrid modules at `modules`: expected array", {
      astPath: "modules",
    });
  }

  const modules = compactMaybe(rawModules);
  if (modules.length === 0) {
    throw new F10Error("INVALID_VALUE", "slideGrid modules must not be empty", {
      astPath: "modules",
    });
  }

  const rawCols = getOwnOption(options, "cols");
  const rawRows = getOwnOption(options, "rows");
  const rawFlow = getOwnOption(options, "flow");
  const rawDividers = getOwnOption(options, "dividers");
  const rawHairline = getOwnOption(options, "hairline");
  const gridLabel = getOwnOption(options, "label");

  const cols =
    rawCols !== undefined ? parseGridDimension(rawCols, "cols", "cols") : profile.gridCols;
  const rows =
    rawRows !== undefined ? parseGridDimension(rawRows, "rows", "rows") : profile.gridRows;
  const flow = rawFlow !== undefined ? parseGridFlow(rawFlow) : "row";
  const dividers = rawDividers !== undefined ? parseGridDividers(rawDividers) : "both";
  const hairlineSide = resolveHairlineSide(rawHairline, profile);

  // Validate module identity, span, and coordinate bounds up front.
  const specs: {
    readonly index: number;
    readonly mod: GridModule;
    readonly colSpan: number;
    readonly rowSpan: number;
    readonly col: number | undefined;
    readonly row: number | undefined;
  }[] = [];

  for (let idx = 0; idx < modules.length; idx += 1) {
    const mod = modules[idx];
    const modPath = `modules[${String(idx)}]`;
    if (
      mod === undefined ||
      typeof mod !== "object" ||
      mod === null ||
      Array.isArray(mod) ||
      getOwnProp(mod, "type") !== "consultingModule" ||
      !Array.isArray(getOwnProp(mod, "body"))
    ) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid slideGrid module at \`${modPath}\`: expected object created by \`module()\``,
        { astPath: modPath },
      );
    }
    const rawSpan = getOwnProp(mod, "span");
    const resolvedSpan =
      rawSpan !== undefined
        ? parseGridSpan(rawSpan, `${modPath}.span`)
        : { colSpan: cols, rowSpan: rows };
    const rawCol = getOwnProp(mod, "col");
    const col =
      rawCol !== undefined ? parseNonNegativeInt(rawCol, `${modPath}.col`, "col") : undefined;
    const rawRow = getOwnProp(mod, "row");
    const row =
      rawRow !== undefined ? parseNonNegativeInt(rawRow, `${modPath}.row`, "row") : undefined;
    const rawGap = getOwnProp(mod, "gap");
    const gap = rawGap !== undefined ? parseModuleGap(rawGap, `${modPath}.gap`) : undefined;
    const rawTag = getOwnProp(mod, "tag");
    const modTag =
      rawTag !== undefined ? assertNonEmptyString(rawTag, `${modPath}.tag`) : undefined;
    const rawTitle = getOwnProp(mod, "title");
    const modTitle =
      rawTitle !== undefined ? assertNonEmptyInlines(rawTitle, `${modPath}.title`) : undefined;
    const rawSubtitle = getOwnProp(mod, "subtitle");
    const modSubtitle =
      rawSubtitle !== undefined
        ? assertNonEmptyInlines(rawSubtitle, `${modPath}.subtitle`)
        : undefined;
    const rawFooter = getOwnProp(mod, "footer");
    const modFooter =
      rawFooter !== undefined ? validateModuleFooter(rawFooter, `${modPath}.footer`) : undefined;
    const validatedBody: FlexItemSpec[] = [];
    for (let bIdx = 0; bIdx < mod.body.length; bIdx += 1) {
      const entry = mod.body[bIdx];
      const itemPath = `${modPath}.body[${String(bIdx)}]`;
      if (entry === undefined) {
        throw new F10Error(
          "INVALID_VALUE",
          `invalid module body child at \`${itemPath}\`: expected NodeSpec or FlexItemSpec`,
          { astPath: itemPath },
        );
      }
      validatedBody.push(normalizeFlexBodyItem(entry, itemPath));
    }
    const modFill = getOwnOption(mod, "fill");
    const modTheme = getOwnOption(mod, "theme");
    const modPadding = getOwnOption(mod, "padding");
    const modLabel = getOwnOption(mod, "label");
    const normalizedMod: GridModule = {
      type: "consultingModule",
      span: resolvedSpan,
      ...(col !== undefined ? { col } : {}),
      ...(row !== undefined ? { row } : {}),
      ...(modTag !== undefined ? { tag: modTag } : {}),
      ...(modTitle !== undefined ? { title: modTitle } : {}),
      ...(modSubtitle !== undefined ? { subtitle: modSubtitle } : {}),
      ...(modFooter !== undefined ? { footer: modFooter } : {}),
      ...(gap !== undefined ? { gap } : {}),
      ...(modFill !== undefined ? { fill: modFill } : {}),
      ...(modTheme !== undefined ? { theme: modTheme } : {}),
      ...(modPadding !== undefined ? { padding: modPadding } : {}),
      ...(modLabel !== undefined ? { label: modLabel } : {}),
      body: validatedBody,
    };

    if (resolvedSpan.colSpan > cols || resolvedSpan.rowSpan > rows) {
      throw new F10Error(
        "INVALID_GRID",
        `module span ${String(resolvedSpan.colSpan)}x${String(resolvedSpan.rowSpan)} at \`${modPath}.span\` exceeds ${String(cols)}x${String(rows)} grid bounds`,
        { astPath: `${modPath}.span` },
      );
    }
    if (col !== undefined && col + resolvedSpan.colSpan > cols) {
      throw new F10Error(
        "INVALID_GRID",
        `module at \`${modPath}.col\` (col=${String(col)}, colSpan=${String(resolvedSpan.colSpan)}) exceeds ${String(cols)} grid columns`,
        { astPath: `${modPath}.col` },
      );
    }
    if (row !== undefined && row + resolvedSpan.rowSpan > rows) {
      throw new F10Error(
        "INVALID_GRID",
        `module at \`${modPath}.row\` (row=${String(row)}, rowSpan=${String(resolvedSpan.rowSpan)}) exceeds ${String(rows)} grid rows`,
        { astPath: `${modPath}.row` },
      );
    }
    specs.push({
      index: idx,
      mod: normalizedMod,
      colSpan: resolvedSpan.colSpan,
      rowSpan: resolvedSpan.rowSpan,
      col,
      row,
    });
  }

  // Three-pass 0-based occupancy packing:
  // 1. fully pinned (col & row), 2. partially pinned (col XOR row), 3. unpinned —
  // preserving source order within each tier under `flow` order.
  const cells: number[] = Array.from({ length: cols * rows }, () => 0);
  const placedByIndex: (PlacedModule | undefined)[] = Array.from(
    { length: specs.length },
    () => undefined,
  );

  for (const spec of specs) {
    if (spec.col === undefined || spec.row === undefined) {
      continue;
    }
    const modPath = `modules[${String(spec.index)}]`;
    if (!canPlace(cells, cols, rows, spec.col, spec.row, spec.colSpan, spec.rowSpan)) {
      throw new F10Error(
        "INVALID_GRID",
        `pinned module ${String(spec.colSpan)}x${String(spec.rowSpan)} at (${String(spec.col)}, ${String(spec.row)}) collides with an occupied grid cell`,
        { astPath: modPath },
      );
    }
    const modId = spec.index + 1;
    markOccupied(cells, cols, spec.col, spec.row, spec.colSpan, spec.rowSpan, modId);
    placedByIndex[spec.index] = {
      index: spec.index,
      modId,
      mod: spec.mod,
      col: spec.col,
      row: spec.row,
      colSpan: spec.colSpan,
      rowSpan: spec.rowSpan,
    };
  }

  const placeWithFlow = (spec: (typeof specs)[number]): void => {
    const modPath = `modules[${String(spec.index)}]`;
    const pos = findAvailablePosition(
      cells,
      cols,
      rows,
      flow,
      spec.colSpan,
      spec.rowSpan,
      spec.col,
      spec.row,
    );
    if (pos === undefined) {
      const pinNote =
        spec.col !== undefined || spec.row !== undefined
          ? ` with pin (col=${String(spec.col ?? "auto")}, row=${String(spec.row ?? "auto")})`
          : "";
      throw new F10Error(
        "INVALID_GRID",
        `module ${String(spec.colSpan)}x${String(spec.rowSpan)}${pinNote} cannot fit in remaining ${String(cols)}x${String(rows)} grid space under "${flow}" flow`,
        { astPath: modPath },
      );
    }
    const modId = spec.index + 1;
    markOccupied(cells, cols, pos.col, pos.row, spec.colSpan, spec.rowSpan, modId);
    placedByIndex[spec.index] = {
      index: spec.index,
      modId,
      mod: spec.mod,
      col: pos.col,
      row: pos.row,
      colSpan: spec.colSpan,
      rowSpan: spec.rowSpan,
    };
  };

  for (const spec of specs) {
    if ((spec.col !== undefined) !== (spec.row !== undefined)) {
      placeWithFlow(spec);
    }
  }

  for (const spec of specs) {
    if (spec.col === undefined && spec.row === undefined) {
      placeWithFlow(spec);
    }
  }

  const items: GridItemSpec[] = [];
  for (const placed of placedByIndex) {
    if (placed === undefined) {
      continue;
    }
    const neighbors = detectNeighbors(cells, cols, rows, placed);
    const stroke = buildCellStroke(neighbors, dividers, hairlineSide);
    const isBottomEdge = placed.row + placed.rowSpan >= rows;
    const content = buildModuleContent(placed.mod, profile);
    const hasScopedSurface = placed.mod.theme !== undefined || placed.mod.fill !== undefined;
    const effectiveFill = resolveScopedSurfaceFill(placed.mod.fill, placed.mod.theme);
    const padding =
      placed.mod.padding !== undefined
        ? placed.mod.padding
        : hasScopedSurface
          ? profile.tintedCardPadding
          : buildDefaultInsets(neighbors, isBottomEdge, profile);

    let cellNode: NodeSpec;
    if (hasScopedSurface && stroke !== undefined) {
      const inner = box(
        {
          ...(placed.mod.theme !== undefined ? { theme: placed.mod.theme } : {}),
          ...(effectiveFill !== undefined ? { fill: effectiveFill } : {}),
          padding,
          align: "stretch",
          valign: "stretch",
        },
        content,
      );
      cellNode = box(
        {
          stroke,
          align: "stretch",
          valign: "stretch",
          ...(placed.mod.label !== undefined ? { label: placed.mod.label } : {}),
        },
        inner,
      );
    } else {
      cellNode = box(
        {
          ...(placed.mod.theme !== undefined ? { theme: placed.mod.theme } : {}),
          ...(effectiveFill !== undefined ? { fill: effectiveFill } : {}),
          padding,
          ...(stroke !== undefined ? { stroke } : {}),
          align: "stretch",
          valign: "stretch",
          ...(placed.mod.label !== undefined ? { label: placed.mod.label } : {}),
        },
        content,
      );
    }

    items.push(
      gridItem(
        {
          col: placed.col,
          row: placed.row,
          colSpan: placed.colSpan,
          rowSpan: placed.rowSpan,
        },
        cellNode,
      ),
    );
  }

  return grid(
    {
      columns: Array.from({ length: cols }, () => fr(1)),
      rows: Array.from({ length: rows }, () => fr(1)),
      colGap: 0,
      rowGap: 0,
      align: "stretch",
      valign: "stretch",
      ...(gridLabel !== undefined ? { label: gridLabel } : {}),
    },
    items,
  );
}
