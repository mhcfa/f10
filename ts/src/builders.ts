import { F10Error, formatUnknownValue } from "./errors.js";
import type { BoxStrokeInput, CellFillInput, EdgesInput, FillInput } from "./shorthands.js";
import {
  normalizeBoxStrokeInput,
  normalizeCellFillInput,
  normalizeEdgesInput,
  normalizeFillInput,
} from "./shorthands.js";
import type {
  Align,
  BoxSpec,
  BoxStrokeSpec,
  CellFillSpec,
  Direction,
  DocumentMetadata,
  DocumentSpec,
  EdgesSpec,
  FillSpec,
  FlexItemSpec,
  GradientPointSpec,
  GradientStopSpec,
  GridColumnTrackSpec,
  GridItemSpec,
  GridRowTrackSpec,
  GridSpec,
  ImageFit,
  ImageSpec,
  InlineSpec,
  Justify,
  LayerItemSpec,
  LayerSpec,
  LinearGradientFillSpec,
  ListItemSpec,
  ListMarkerSpec,
  ListSpec,
  NodeSpec,
  PageEntrySpec,
  PageSizeSpec,
  PageSpec,
  RowSpec,
  RuleSpec,
  SolidFillSpec,
  SpanStyleSpec,
  StackSpec,
  StrokeStyle,
  TableBorderSpec,
  TableCellSpec,
  TableColumnSpec,
  TableColumnWidthSpec,
  TableHeaderRowSpec,
  TableRowKind,
  TableRowSpec,
  TableSpec,
  TextAlign,
  TextSpec,
  ThemeSpec,
} from "./spec.js";
import {
  assertArrayInput,
  defineDataProperty,
  formatMapKey,
  mapDense,
  normalizeFiniteNumber,
  normalizeGridColumnTrack,
  normalizeGridRowTrack,
  normalizeInline,
  normalizeLinearGradient,
  normalizeListMarker,
  normalizeSlotSize,
  normalizeSpanStyle,
  normalizeTableColumnWidth,
  normalizeThemeSpec,
} from "./validate.js";

/** Conditional authoring wrapper; `null`, `undefined`, and `false` entries are omitted. */
export type Maybe<T> = T | null | undefined | false;

export const PAGE_SIZES = {
  "16:9": { width: 960, height: 540 },
  "4:5": { width: 540, height: 675 },
  A4: { width: 595.28, height: 841.89 },
  Letter: { width: 612, height: 792 },
} as const;

export type PageSizePreset = keyof typeof PAGE_SIZES;

export type PageOrientation = "portrait" | "landscape";

export type InlineInput = string | InlineSpec;

export type InlinesInput = InlineInput | readonly Maybe<InlineInput>[];

export type FlexChildInput = NodeSpec | FlexItemSpec;

export type GridChildInput = NodeSpec | GridItemSpec;

export interface LayerItemInput extends LayerItemOptions {
  readonly node: NodeSpec;
}

export type LayerChildInput = NodeSpec | LayerItemInput;

export interface ListItemObjectInput {
  readonly runs: InlinesInput;
  readonly children?: readonly Maybe<ListItemInput>[];
}

export type ListItemInput =
  | string
  | InlineSpec
  | readonly Maybe<InlineInput>[]
  | ListItemObjectInput;

export interface TableColumnOptions {
  readonly align?: TextAlign;
  readonly fill?: FillInput;
  readonly color?: string;
  readonly textStyle?: string;
}

export interface TableColumnInput extends TableColumnOptions {
  readonly width: TableColumnWidthSpec;
}

export interface TableCellOptions {
  readonly colSpan?: number;
  readonly align?: TextAlign;
  readonly valign?: TextAlign;
  readonly indent?: number;
  readonly fill?: CellFillInput;
  readonly color?: string;
  readonly textStyle?: string;
}

export interface TableCellObjectInput extends TableCellOptions {
  readonly runs: InlinesInput;
}

export type TableCellInput =
  | string
  | InlineSpec
  | readonly Maybe<InlineInput>[]
  | TableCellObjectInput;

export interface TableHeaderRowOptions {
  readonly fill?: FillInput;
}

export interface TableHeaderRowObjectInput {
  readonly fill?: FillInput;
  readonly cells: readonly Maybe<TableCellInput>[];
}

export type TableHeaderRowInput = readonly Maybe<TableCellInput>[] | TableHeaderRowObjectInput;

export interface TableRowOptions {
  readonly kind?: TableRowKind;
  readonly fill?: FillInput;
}

export interface TableRowObjectInput {
  readonly kind?: TableRowKind;
  readonly fill?: FillInput;
  readonly cells: readonly Maybe<TableCellInput>[];
}

export type TableRowInput = readonly Maybe<TableCellInput>[] | TableRowObjectInput;

export interface DocumentOptions {
  readonly metadata?: DocumentMetadata;
  readonly defaultPageSize: PageSizeSpec;
  readonly themes: Readonly<Record<string, ThemeSpec>>;
  readonly defaultTheme: string;
  readonly pages: readonly Maybe<PageEntrySpec>[];
}

export interface PageOptions {
  readonly id?: string;
  readonly size?: PageSizeSpec;
  readonly fill?: FillInput;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly theme?: string;
  readonly root?: Maybe<NodeSpec>;
}

export interface BoxOptions {
  readonly width?: number;
  readonly height?: number;
  readonly maxWidth?: number;
  readonly aspect?: number;
  readonly padding?: EdgesInput;
  readonly fill?: FillInput;
  readonly stroke?: BoxStrokeInput;
  readonly radius?: number;
  readonly clip?: boolean;
  readonly opacity?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly theme?: string;
  readonly label?: string;
  readonly child?: Maybe<NodeSpec>;
}

export interface StackOptions {
  readonly gap?: number;
  readonly align?: Align;
  readonly justify?: Justify;
  readonly label?: string;
}

export interface RowOptions {
  readonly gap?: number;
  readonly valign?: Align;
  readonly justify?: Justify;
  readonly label?: string;
}

export interface GridOptions {
  readonly cols?: number;
  readonly columns?: readonly GridColumnTrackSpec[];
  readonly rows?: readonly GridRowTrackSpec[];
  readonly gap?: number;
  readonly colGap?: number;
  readonly rowGap?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly label?: string;
}

export interface GridItemOptions {
  readonly col?: number;
  readonly row?: number;
  readonly colSpan?: number;
  readonly rowSpan?: number;
}

export interface LayerOptions {
  readonly label?: string;
}

export interface LayerItemOptions {
  readonly align?: Align;
  readonly valign?: Align;
  readonly inset?: EdgesInput;
}

export interface TextOptions {
  readonly color?: string;
  readonly align?: TextAlign;
  readonly label?: string;
}

export interface ListOptions {
  readonly textStyle: string;
  readonly color?: string;
  readonly marker: ListMarkerSpec;
  readonly markerColor?: string;
  readonly markerTextStyle?: string;
  readonly indent: number;
  readonly subIndent: number;
  readonly itemGap?: number;
  readonly label?: string;
  readonly items?: readonly Maybe<ListItemInput>[];
}

export interface TableOptions {
  readonly tableStyle: string;
  readonly columns: readonly Maybe<TableColumnInput>[];
  readonly headers?: readonly Maybe<TableHeaderRowInput>[];
  readonly rows?: readonly Maybe<TableRowInput>[];
  readonly label?: string;
}

export interface BoxWrapperOptions {
  readonly width?: number;
  readonly height?: number;
  readonly maxWidth?: number;
  readonly aspect?: number;
  readonly padding?: EdgesInput;
  readonly fill?: FillInput;
  readonly stroke?: BoxStrokeInput;
  readonly radius?: number;
  readonly clip?: boolean;
  readonly opacity?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly theme?: string;
}

export type ImageBoxOptions = BoxWrapperOptions;

interface ImageLeafBaseOptions {
  readonly fit?: ImageFit;
  readonly label?: string;
}

export type ImageLeafOptions = ImageLeafBaseOptions & {
  readonly [K in keyof ImageBoxOptions]?: never;
};

export type ImageOptions = ImageLeafBaseOptions & ImageBoxOptions;

export interface RuleOptions {
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
  readonly label?: string;
}

export interface SpacerOptions {
  readonly width?: number;
  readonly height?: number;
  readonly label?: string;
}

export interface LinearGradientOptions {
  readonly start: GradientPointSpec;
  readonly end: GradientPointSpec;
  readonly stops: readonly GradientStopSpec[];
}

export interface NumberMarkerOptions {
  readonly start?: number;
  readonly suffix?: string;
}

export function isReadonlyArray(value: unknown): value is readonly unknown[] {
  return Array.isArray(value);
}

export function compactMaybe<T>(items: readonly Maybe<T>[]): T[] {
  const result: T[] = [];
  for (const item of items) {
    if (item !== null && item !== undefined && item !== false) {
      result.push(item);
    }
  }
  return result;
}

export function normalizeMaybeValue<T>(value: Maybe<T>): T | undefined {
  return value === null || value === undefined || value === false ? undefined : value;
}

function assertNever(value: never, context: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    `unexpected ${context} variant: ${formatUnknownValue(value)}`,
  );
}

// ---------------------------------------------------------------------------
// Page size, edges, fills, tracks, borders, markers, and inline helpers
// ---------------------------------------------------------------------------

/**
 * Resolves a named page size preset in PostScript points (`pt`), optionally swapping
 * dimensions to match `orientation` (`"portrait"` | `"landscape"`).
 */
export function pageSize(preset: PageSizePreset, orientation?: PageOrientation): PageSizeSpec {
  if (typeof preset !== "string" || !Object.hasOwn(PAGE_SIZES, preset)) {
    throw new F10Error(
      "INVALID_VALUE",
      `unknown page size preset \`${formatUnknownValue(preset)}\``,
    );
  }
  const base = PAGE_SIZES[preset];
  if (orientation === undefined) {
    return { width: base.width, height: base.height };
  }
  if (orientation === "landscape") {
    return {
      width: Math.max(base.width, base.height),
      height: Math.min(base.width, base.height),
    };
  }
  if (orientation === "portrait") {
    return {
      width: Math.min(base.width, base.height),
      height: Math.max(base.width, base.height),
    };
  }
  return assertNever(orientation, "page orientation");
}

export function edges(input: EdgesInput): EdgesSpec {
  return normalizeEdgesInput(input, "edges");
}

export function solidFill(color: string): SolidFillSpec {
  return { type: "solid", color };
}

export function linearGradient(options: LinearGradientOptions): LinearGradientFillSpec {
  return normalizeLinearGradient(options, "");
}

export function noFill(): { readonly type: "none" } {
  return { type: "none" };
}

export function pt(value: number): { readonly type: "pt"; readonly value: number } {
  return { type: "pt", value: normalizeFiniteNumber(value, "value") };
}

export function fr(weight: number): { readonly type: "fr"; readonly weight: number } {
  return { type: "fr", weight: normalizeFiniteNumber(weight, "weight") };
}

export function autoTrack(): { readonly type: "auto" } {
  return { type: "auto" };
}

export function solidBorder(weight: number, color: string): TableBorderSpec {
  return { type: "solid", weight: normalizeFiniteNumber(weight, "weight"), color };
}

export function dashedBorder(weight: number, color: string): TableBorderSpec {
  return { type: "dashed", weight: normalizeFiniteNumber(weight, "weight"), color };
}

export function dottedBorder(weight: number, color: string): TableBorderSpec {
  return { type: "dotted", weight: normalizeFiniteNumber(weight, "weight"), color };
}

export function doubleBorder(weight: number, gap: number, color: string): TableBorderSpec {
  return {
    type: "double",
    weight: normalizeFiniteNumber(weight, "weight"),
    gap: normalizeFiniteNumber(gap, "gap"),
    color,
  };
}

export function discMarker(size: number): ListMarkerSpec {
  return { type: "disc", size: normalizeFiniteNumber(size, "size") };
}

export function squareMarker(size: number): ListMarkerSpec {
  return { type: "square", size: normalizeFiniteNumber(size, "size") };
}

export function dashMarker(width: number, thickness: number): ListMarkerSpec {
  return {
    type: "dash",
    width: normalizeFiniteNumber(width, "width"),
    thickness: normalizeFiniteNumber(thickness, "thickness"),
  };
}

export function numberMarker(options?: NumberMarkerOptions): ListMarkerSpec {
  const out: { type: "number"; start?: number; suffix?: string } = { type: "number" };
  if (options?.start !== undefined) {
    out.start = normalizeFiniteNumber(options.start, "start");
  }
  if (options?.suffix !== undefined) {
    out.suffix = options.suffix;
  }
  return out;
}

function normalizeInlinesInput(input: InlinesInput, runsPath: string): readonly InlineSpec[] {
  if (typeof input === "string") {
    return [{ type: "text", text: input }];
  }
  if (isReadonlyArray(input)) {
    const compacted = compactMaybe(input);
    return compacted.map((entry, idx) =>
      typeof entry === "string"
        ? { type: "text", text: entry }
        : normalizeInline(entry, `${runsPath}[${idx}]`),
    );
  }
  return [normalizeInline(input, `${runsPath}[0]`)];
}

export function textRun(content: string): InlineSpec {
  return { type: "text", text: content };
}

export function strong(runs: InlinesInput): InlineSpec {
  return { type: "strong", runs: normalizeInlinesInput(runs, "runs") };
}

export function emph(runs: InlinesInput): InlineSpec {
  return { type: "emph", runs: normalizeInlinesInput(runs, "runs") };
}

export function sup(runs: InlinesInput): InlineSpec {
  return { type: "sup", runs: normalizeInlinesInput(runs, "runs") };
}

export function link(href: string, runs: InlinesInput): InlineSpec {
  return { type: "link", href, runs: normalizeInlinesInput(runs, "runs") };
}

export function span(style: SpanStyleSpec, runs: InlinesInput): InlineSpec {
  return {
    type: "span",
    style: normalizeSpanStyle(style, "style"),
    runs: normalizeInlinesInput(runs, "runs"),
  };
}

export function pageNumber(): InlineSpec {
  return { type: "pageNumber" };
}

export function totalPages(): InlineSpec {
  return { type: "totalPages" };
}

export function pageRef(targetId: string): InlineSpec {
  return { type: "pageRef", targetId };
}

// ---------------------------------------------------------------------------
// Document & Page builders
// ---------------------------------------------------------------------------

export function document(options: DocumentOptions): DocumentSpec {
  const defaultPageSize: PageSizeSpec = {
    width: normalizeFiniteNumber(options.defaultPageSize.width, "defaultPageSize.width"),
    height: normalizeFiniteNumber(options.defaultPageSize.height, "defaultPageSize.height"),
  };

  const themes: Record<string, ThemeSpec> = {};
  for (const [key, value] of Object.entries(options.themes)) {
    if (value === undefined) continue;
    defineDataProperty(themes, key, normalizeThemeSpec(value, formatMapKey("themes", key)));
  }

  const pages = compactMaybe(options.pages);

  const out: {
    metadata?: DocumentMetadata;
    defaultPageSize: PageSizeSpec;
    themes: Readonly<Record<string, ThemeSpec>>;
    defaultTheme: string;
    pages: readonly PageEntrySpec[];
  } = {
    defaultPageSize,
    themes,
    defaultTheme: options.defaultTheme,
    pages,
  };

  if (options.metadata !== undefined) {
    const meta: {
      title?: string;
      author?: string;
      subject?: string;
      keywords?: readonly string[];
    } = {};
    if (options.metadata.title !== undefined) meta.title = options.metadata.title;
    if (options.metadata.author !== undefined) meta.author = options.metadata.author;
    if (options.metadata.subject !== undefined) meta.subject = options.metadata.subject;
    if (options.metadata.keywords !== undefined) {
      assertArrayInput(options.metadata.keywords, "metadata.keywords");
      meta.keywords = [...options.metadata.keywords];
    }
    out.metadata = meta;
  }

  return out;
}

export function page(options?: PageOptions, root?: Maybe<NodeSpec>): PageSpec {
  if (options?.root !== undefined && root !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "page cannot specify `root` in both options and the second argument",
    );
  }

  const out: {
    type: "page";
    id?: string;
    size?: PageSizeSpec;
    fill?: FillSpec;
    pageNumber?: string;
    bookmark?: string;
    theme?: string;
    root?: NodeSpec;
  } = { type: "page" };

  if (options?.id !== undefined) out.id = options.id;
  if (options?.size !== undefined) {
    out.size = {
      width: normalizeFiniteNumber(options.size.width, "size.width"),
      height: normalizeFiniteNumber(options.size.height, "size.height"),
    };
  }
  if (options?.fill !== undefined) {
    out.fill = normalizeFillInput(options.fill, "fill");
  }
  if (options?.pageNumber !== undefined) out.pageNumber = options.pageNumber;
  if (options?.bookmark !== undefined) out.bookmark = options.bookmark;
  if (options?.theme !== undefined) out.theme = options.theme;

  const resolvedRoot = normalizeMaybeValue(options?.root !== undefined ? options.root : root);
  if (resolvedRoot !== undefined) {
    out.root = resolvedRoot;
  }

  return out;
}

// ---------------------------------------------------------------------------
// Container builders & slot helpers
// ---------------------------------------------------------------------------

export function box(options?: BoxOptions, child?: Maybe<NodeSpec>): BoxSpec {
  if (options?.child !== undefined && child !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "box cannot specify `child` in both options and the second argument",
    );
  }

  const out: {
    type: "box";
    width?: number;
    height?: number;
    maxWidth?: number;
    aspect?: number;
    padding?: EdgesSpec;
    fill?: FillSpec;
    stroke?: BoxStrokeSpec;
    radius?: number;
    clip?: boolean;
    opacity?: number;
    align?: Align;
    valign?: Align;
    theme?: string;
    label?: string;
    child?: NodeSpec;
  } = { type: "box" };

  if (options?.width !== undefined) {
    out.width = normalizeFiniteNumber(options.width, "width");
  }
  if (options?.height !== undefined) {
    out.height = normalizeFiniteNumber(options.height, "height");
  }
  if (options?.maxWidth !== undefined) {
    out.maxWidth = normalizeFiniteNumber(options.maxWidth, "maxWidth");
  }
  if (options?.aspect !== undefined) {
    out.aspect = normalizeFiniteNumber(options.aspect, "aspect");
  }
  if (options?.padding !== undefined) {
    out.padding = normalizeEdgesInput(options.padding, "padding");
  }
  if (options?.fill !== undefined) {
    out.fill = normalizeFillInput(options.fill, "fill");
  }
  if (options?.stroke !== undefined) {
    const normalizedStroke = normalizeBoxStrokeInput(options.stroke, "stroke");
    if (normalizedStroke !== undefined) {
      out.stroke = normalizedStroke;
    }
  }
  if (options?.radius !== undefined) {
    out.radius = normalizeFiniteNumber(options.radius, "radius");
  }
  if (options?.clip !== undefined) out.clip = options.clip;
  if (options?.opacity !== undefined) {
    out.opacity = normalizeFiniteNumber(options.opacity, "opacity");
  }
  if (options?.align !== undefined) out.align = options.align;
  if (options?.valign !== undefined) out.valign = options.valign;
  if (options?.theme !== undefined) out.theme = options.theme;
  if (options?.label !== undefined) out.label = options.label;

  const resolvedChild = normalizeMaybeValue(options?.child !== undefined ? options.child : child);
  if (resolvedChild !== undefined) {
    out.child = resolvedChild;
  }

  return out;
}

export function spacer(options: SpacerOptions): BoxSpec {
  if (options.width === undefined && options.height === undefined) {
    throw new F10Error("INVALID_VALUE", "spacer requires at least one of `width` or `height`");
  }
  const projected: { width?: number; height?: number; label?: string } = {};
  if (options.width !== undefined) projected.width = options.width;
  if (options.height !== undefined) projected.height = options.height;
  if (options.label !== undefined) projected.label = options.label;
  return box(projected);
}

export function vSpacer(height: number, label?: string): BoxSpec {
  return spacer(label !== undefined ? { height, label } : { height });
}

export function hSpacer(width: number, label?: string): BoxSpec {
  return spacer(label !== undefined ? { width, label } : { width });
}

export function autoSlot(node: NodeSpec): FlexItemSpec {
  return { size: { type: "auto" }, node };
}

export function flex(weight: number, node: NodeSpec): FlexItemSpec {
  return {
    size: { type: "flex", weight: normalizeFiniteNumber(weight, "size.weight") },
    node,
  };
}

export function spring(weight = 1, label?: string): FlexItemSpec {
  return flex(weight, box(label !== undefined ? { label } : undefined));
}

function isOwnNodeWrapper<T extends { readonly node: NodeSpec }>(value: NodeSpec | T): value is T {
  return Object.hasOwn(value, "node");
}

function isOwnTaggedInline(
  value: InlineSpec | ListItemObjectInput | TableCellObjectInput,
): value is InlineSpec {
  return Object.hasOwn(value, "type");
}

function normalizeFlexChild(item: FlexChildInput, idx: number): FlexItemSpec {
  if (isOwnNodeWrapper(item)) {
    if (item.size === undefined) {
      return { size: { type: "auto" }, node: item.node };
    }
    return {
      size: normalizeSlotSize(item.size, `children[${idx}].size`),
      node: item.node,
    };
  }
  return { size: { type: "auto" }, node: item };
}

export function stack(children: readonly Maybe<FlexChildInput>[]): StackSpec;
export function stack(
  options: StackOptions,
  children?: readonly Maybe<FlexChildInput>[],
): StackSpec;
export function stack(
  optionsOrChildren: StackOptions | readonly Maybe<FlexChildInput>[],
  maybeChildren?: readonly Maybe<FlexChildInput>[],
): StackSpec {
  if (isReadonlyArray(optionsOrChildren)) {
    if (maybeChildren !== undefined) {
      throw new F10Error(
        "INVALID_VALUE",
        "stack cannot specify a second argument when the first argument is a children array",
      );
    }
    return {
      type: "stack",
      children: compactMaybe(optionsOrChildren).map(normalizeFlexChild),
    };
  }
  const options = optionsOrChildren;
  const out: {
    type: "stack";
    gap?: number;
    align?: Align;
    justify?: Justify;
    label?: string;
    children: readonly FlexItemSpec[];
  } = {
    type: "stack",
    children: compactMaybe(maybeChildren ?? []).map(normalizeFlexChild),
  };
  if (options.gap !== undefined) out.gap = normalizeFiniteNumber(options.gap, "gap");
  if (options.align !== undefined) out.align = options.align;
  if (options.justify !== undefined) out.justify = options.justify;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export function row(children: readonly Maybe<FlexChildInput>[]): RowSpec;
export function row(options: RowOptions, children?: readonly Maybe<FlexChildInput>[]): RowSpec;
export function row(
  optionsOrChildren: RowOptions | readonly Maybe<FlexChildInput>[],
  maybeChildren?: readonly Maybe<FlexChildInput>[],
): RowSpec {
  if (isReadonlyArray(optionsOrChildren)) {
    if (maybeChildren !== undefined) {
      throw new F10Error(
        "INVALID_VALUE",
        "row cannot specify a second argument when the first argument is a children array",
      );
    }
    return {
      type: "row",
      children: compactMaybe(optionsOrChildren).map(normalizeFlexChild),
    };
  }
  const options = optionsOrChildren;
  const out: {
    type: "row";
    gap?: number;
    valign?: Align;
    justify?: Justify;
    label?: string;
    children: readonly FlexItemSpec[];
  } = {
    type: "row",
    children: compactMaybe(maybeChildren ?? []).map(normalizeFlexChild),
  };
  if (options.gap !== undefined) out.gap = normalizeFiniteNumber(options.gap, "gap");
  if (options.valign !== undefined) out.valign = options.valign;
  if (options.justify !== undefined) out.justify = options.justify;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export function gridItem(options: GridItemOptions, node: NodeSpec): GridItemSpec {
  const out: {
    col?: number;
    row?: number;
    colSpan?: number;
    rowSpan?: number;
    node: NodeSpec;
  } = { node };
  if (options.col !== undefined) out.col = normalizeFiniteNumber(options.col, "col");
  if (options.row !== undefined) out.row = normalizeFiniteNumber(options.row, "row");
  if (options.colSpan !== undefined) {
    out.colSpan = normalizeFiniteNumber(options.colSpan, "colSpan");
  }
  if (options.rowSpan !== undefined) {
    out.rowSpan = normalizeFiniteNumber(options.rowSpan, "rowSpan");
  }
  return out;
}

function normalizeGridChild(item: GridChildInput, idx: number): GridItemSpec {
  if (isOwnNodeWrapper(item)) {
    const out: {
      col?: number;
      row?: number;
      colSpan?: number;
      rowSpan?: number;
      node: NodeSpec;
    } = { node: item.node };
    if (item.col !== undefined) out.col = normalizeFiniteNumber(item.col, `children[${idx}].col`);
    if (item.row !== undefined) out.row = normalizeFiniteNumber(item.row, `children[${idx}].row`);
    if (item.colSpan !== undefined) {
      out.colSpan = normalizeFiniteNumber(item.colSpan, `children[${idx}].colSpan`);
    }
    if (item.rowSpan !== undefined) {
      out.rowSpan = normalizeFiniteNumber(item.rowSpan, `children[${idx}].rowSpan`);
    }
    return out;
  }
  return { node: item };
}

const MAX_GRID_COLS = 10_000;

export function grid(options: GridOptions, children?: readonly Maybe<GridChildInput>[]): GridSpec {
  const hasCols = options.cols !== undefined;
  const hasColumns = options.columns !== undefined;
  if (hasCols && hasColumns) {
    throw new F10Error("INVALID_GRID", "grid cannot specify both `cols` and `columns`");
  }
  if (!hasCols && !hasColumns) {
    throw new F10Error("INVALID_GRID", "grid requires either `cols` or `columns`");
  }

  let columns: readonly GridColumnTrackSpec[];
  if (options.cols !== undefined) {
    const count = normalizeFiniteNumber(options.cols, "cols");
    if (!Number.isInteger(count) || count < 1 || count > MAX_GRID_COLS) {
      throw new F10Error(
        "INVALID_VALUE",
        `grid \`cols\` (${count}) must be an integer within 1..=${MAX_GRID_COLS}`,
        { astPath: "cols" },
      );
    }
    columns = Array.from({ length: count }, () => ({ type: "fr" as const, weight: 1 }));
  } else {
    columns = mapDense(options.columns ?? [], (track, idx) => {
      const trackPath = `columns[${idx}]`;
      if (track === undefined) {
        throw new F10Error("INVALID_VALUE", `invalid value at \`${trackPath}\`: expected object`, {
          astPath: trackPath,
        });
      }
      return normalizeGridColumnTrack(track, trackPath);
    });
  }

  const normalizedGap =
    options.gap !== undefined ? normalizeFiniteNumber(options.gap, "gap") : undefined;
  const colGap =
    options.colGap !== undefined ? normalizeFiniteNumber(options.colGap, "colGap") : normalizedGap;
  const rowGap =
    options.rowGap !== undefined ? normalizeFiniteNumber(options.rowGap, "rowGap") : normalizedGap;

  const out: {
    type: "grid";
    columns: readonly GridColumnTrackSpec[];
    rows?: readonly GridRowTrackSpec[];
    colGap?: number;
    rowGap?: number;
    align?: Align;
    valign?: Align;
    label?: string;
    children: readonly GridItemSpec[];
  } = {
    type: "grid",
    columns,
    children: compactMaybe(children ?? []).map(normalizeGridChild),
  };

  if (options.rows !== undefined) {
    out.rows = mapDense(options.rows, (track, idx) => {
      const trackPath = `rows[${idx}]`;
      if (track === undefined) {
        throw new F10Error("INVALID_VALUE", `invalid value at \`${trackPath}\`: expected object`, {
          astPath: trackPath,
        });
      }
      return normalizeGridRowTrack(track, trackPath);
    });
  }
  if (colGap !== undefined) out.colGap = colGap;
  if (rowGap !== undefined) out.rowGap = rowGap;
  if (options.align !== undefined) out.align = options.align;
  if (options.valign !== undefined) out.valign = options.valign;
  if (options.label !== undefined) out.label = options.label;

  return out;
}

export function layerItem(options: LayerItemOptions, node: NodeSpec): LayerItemSpec {
  const out: {
    align?: Align;
    valign?: Align;
    inset?: EdgesSpec;
    node: NodeSpec;
  } = { node };
  if (options.align !== undefined) out.align = options.align;
  if (options.valign !== undefined) out.valign = options.valign;
  if (options.inset !== undefined) {
    out.inset = normalizeEdgesInput(options.inset, "inset");
  }
  return out;
}

function normalizeLayerChild(item: LayerChildInput, idx: number): LayerItemSpec {
  if (isOwnNodeWrapper(item)) {
    const out: {
      align?: Align;
      valign?: Align;
      inset?: EdgesSpec;
      node: NodeSpec;
    } = { node: item.node };
    if (item.align !== undefined) out.align = item.align;
    if (item.valign !== undefined) out.valign = item.valign;
    if (item.inset !== undefined) {
      out.inset = normalizeEdgesInput(item.inset, `children[${idx}].inset`);
    }
    return out;
  }
  return { node: item };
}

export function layer(children: readonly Maybe<LayerChildInput>[]): LayerSpec;
export function layer(
  options: LayerOptions,
  children?: readonly Maybe<LayerChildInput>[],
): LayerSpec;
export function layer(
  optionsOrChildren: LayerOptions | readonly Maybe<LayerChildInput>[],
  maybeChildren?: readonly Maybe<LayerChildInput>[],
): LayerSpec {
  if (isReadonlyArray(optionsOrChildren)) {
    if (maybeChildren !== undefined) {
      throw new F10Error(
        "INVALID_VALUE",
        "layer cannot specify a second argument when the first argument is a children array",
      );
    }
    return {
      type: "layer",
      children: compactMaybe(optionsOrChildren).map(normalizeLayerChild),
    };
  }
  const out: {
    type: "layer";
    label?: string;
    children: readonly LayerItemSpec[];
  } = {
    type: "layer",
    children: compactMaybe(maybeChildren ?? []).map(normalizeLayerChild),
  };
  if (optionsOrChildren.label !== undefined) out.label = optionsOrChildren.label;
  return out;
}

// ---------------------------------------------------------------------------
// Leaf builders: text, list, table, image, rule
// ---------------------------------------------------------------------------

export function text(textStyle: string, runs: InlinesInput, options?: TextOptions): TextSpec {
  const out: {
    type: "text";
    textStyle: string;
    color?: string;
    align?: TextAlign;
    label?: string;
    runs: readonly InlineSpec[];
  } = {
    type: "text",
    textStyle,
    runs: normalizeInlinesInput(runs, "runs"),
  };
  if (options?.color !== undefined) out.color = options.color;
  if (options?.align !== undefined) out.align = options.align;
  if (options?.label !== undefined) out.label = options.label;
  return out;
}

function normalizeListItemInput(input: ListItemInput, itemPath: string): ListItemSpec {
  if (typeof input === "string") {
    return { runs: [{ type: "text", text: input }] };
  }
  if (isReadonlyArray(input)) {
    return { runs: normalizeInlinesInput(input, `${itemPath}.runs`) };
  }
  if (isOwnTaggedInline(input)) {
    return { runs: [normalizeInline(input, `${itemPath}.runs[0]`)] };
  }
  const runs = normalizeInlinesInput(input.runs, `${itemPath}.runs`);
  const nested =
    input.children !== undefined
      ? compactMaybe(input.children).map((child, idx) =>
          normalizeListItemInput(child, `${itemPath}.children[${idx}]`),
        )
      : [];
  return nested.length > 0 ? { runs, children: nested } : { runs };
}

export function listItem(
  runs: InlinesInput,
  children?: readonly Maybe<ListItemInput>[],
): ListItemSpec {
  const normalizedRuns = normalizeInlinesInput(runs, "runs");
  const normalizedChildren =
    children !== undefined
      ? compactMaybe(children).map((child, idx) =>
          normalizeListItemInput(child, `children[${idx}]`),
        )
      : [];
  return normalizedChildren.length > 0
    ? { runs: normalizedRuns, children: normalizedChildren }
    : { runs: normalizedRuns };
}

export function list(options: ListOptions, items?: readonly Maybe<ListItemInput>[]): ListSpec {
  if (options.items !== undefined && items !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "list cannot specify `items` in both options and the second argument",
    );
  }

  const rawItems = options.items ?? items ?? [];
  const normalizedItems = compactMaybe(rawItems).map((item, idx) =>
    normalizeListItemInput(item, `items[${idx}]`),
  );

  const out: {
    type: "list";
    textStyle: string;
    color?: string;
    marker: ListMarkerSpec;
    markerColor?: string;
    markerTextStyle?: string;
    indent: number;
    subIndent: number;
    itemGap?: number;
    label?: string;
    items: readonly ListItemSpec[];
  } = {
    type: "list",
    textStyle: options.textStyle,
    marker: normalizeListMarker(options.marker, "marker"),
    indent: normalizeFiniteNumber(options.indent, "indent"),
    subIndent: normalizeFiniteNumber(options.subIndent, "subIndent"),
    items: normalizedItems,
  };
  if (options.color !== undefined) out.color = options.color;
  if (options.markerColor !== undefined) out.markerColor = options.markerColor;
  if (options.markerTextStyle !== undefined) out.markerTextStyle = options.markerTextStyle;
  if (options.itemGap !== undefined) {
    out.itemGap = normalizeFiniteNumber(options.itemGap, "itemGap");
  }
  if (options.label !== undefined) out.label = options.label;
  return out;
}

function normalizeTableColumnInput(col: TableColumnInput, astPath: string): TableColumnSpec {
  const out: {
    width: TableColumnWidthSpec;
    align?: TextAlign;
    fill?: FillSpec;
    color?: string;
    textStyle?: string;
  } = {
    width: normalizeTableColumnWidth(col.width, `${astPath}.width`),
  };
  if (col.align !== undefined) out.align = col.align;
  if (col.fill !== undefined) out.fill = normalizeFillInput(col.fill, `${astPath}.fill`);
  if (col.color !== undefined) out.color = col.color;
  if (col.textStyle !== undefined) out.textStyle = col.textStyle;
  return out;
}

export function tableColumn(
  width: TableColumnWidthSpec,
  options?: TableColumnOptions,
): TableColumnSpec {
  return normalizeTableColumnInput(
    {
      width,
      ...(options?.align !== undefined ? { align: options.align } : {}),
      ...(options?.fill !== undefined ? { fill: options.fill } : {}),
      ...(options?.color !== undefined ? { color: options.color } : {}),
      ...(options?.textStyle !== undefined ? { textStyle: options.textStyle } : {}),
    },
    "column",
  );
}

function normalizeTableCellObjectInput(
  input: TableCellObjectInput,
  cellPath: string,
): TableCellSpec {
  const out: {
    colSpan?: number;
    align?: TextAlign;
    valign?: TextAlign;
    indent?: number;
    fill?: CellFillSpec;
    color?: string;
    textStyle?: string;
    runs: readonly InlineSpec[];
  } = {
    runs: [],
  };
  if (input.colSpan !== undefined) {
    out.colSpan = normalizeFiniteNumber(input.colSpan, `${cellPath}.colSpan`);
  }
  if (input.align !== undefined) out.align = input.align;
  if (input.valign !== undefined) out.valign = input.valign;
  if (input.indent !== undefined) {
    out.indent = normalizeFiniteNumber(input.indent, `${cellPath}.indent`);
  }
  if (input.fill !== undefined) {
    out.fill = normalizeCellFillInput(input.fill, `${cellPath}.fill`);
  }
  if (input.color !== undefined) out.color = input.color;
  if (input.textStyle !== undefined) out.textStyle = input.textStyle;
  out.runs = normalizeInlinesInput(input.runs, `${cellPath}.runs`);
  return out;
}

function normalizeTableCellInput(input: TableCellInput, cellPath: string): TableCellSpec {
  if (typeof input === "string") {
    return { runs: [{ type: "text", text: input }] };
  }
  if (isReadonlyArray(input)) {
    return { runs: normalizeInlinesInput(input, `${cellPath}.runs`) };
  }
  if (isOwnTaggedInline(input)) {
    return { runs: [normalizeInline(input, `${cellPath}.runs[0]`)] };
  }
  return normalizeTableCellObjectInput(input, cellPath);
}

export function tableCell(runs: InlinesInput, options?: TableCellOptions): TableCellSpec {
  return normalizeTableCellObjectInput({ ...options, runs }, "cell");
}

function normalizeTableHeaderRowInput(
  input: TableHeaderRowInput,
  rowPath: string,
): TableHeaderRowSpec {
  if (isReadonlyArray(input)) {
    return {
      cells: compactMaybe(input).map((cell, idx) =>
        normalizeTableCellInput(cell, `${rowPath}.cells[${idx}]`),
      ),
    };
  }
  const cells = compactMaybe(input.cells).map((cell, idx) =>
    normalizeTableCellInput(cell, `${rowPath}.cells[${idx}]`),
  );
  if (input.fill !== undefined) {
    return { fill: normalizeFillInput(input.fill, `${rowPath}.fill`), cells };
  }
  return { cells };
}

export function tableHeaderRow(
  cells: readonly Maybe<TableCellInput>[],
  options?: TableHeaderRowOptions,
): TableHeaderRowSpec {
  return normalizeTableHeaderRowInput(
    options?.fill !== undefined ? { fill: options.fill, cells } : { cells },
    "header",
  );
}

function normalizeTableRowInput(input: TableRowInput, rowPath: string): TableRowSpec {
  if (isReadonlyArray(input)) {
    return {
      cells: compactMaybe(input).map((cell, idx) =>
        normalizeTableCellInput(cell, `${rowPath}.cells[${idx}]`),
      ),
    };
  }
  const cells = compactMaybe(input.cells).map((cell, idx) =>
    normalizeTableCellInput(cell, `${rowPath}.cells[${idx}]`),
  );
  const out: {
    kind?: TableRowKind;
    fill?: FillSpec;
    cells: readonly TableCellSpec[];
  } = { cells };
  if (input.kind !== undefined) out.kind = input.kind;
  if (input.fill !== undefined) {
    out.fill = normalizeFillInput(input.fill, `${rowPath}.fill`);
  }
  return out;
}

export function tableRow(
  cells: readonly Maybe<TableCellInput>[],
  options?: TableRowOptions,
): TableRowSpec {
  return normalizeTableRowInput(
    {
      ...(options?.kind !== undefined ? { kind: options.kind } : {}),
      ...(options?.fill !== undefined ? { fill: options.fill } : {}),
      cells,
    },
    "row",
  );
}

export function table(options: TableOptions): TableSpec {
  const columns = compactMaybe(options.columns).map((col, idx) =>
    normalizeTableColumnInput(col, `columns[${idx}]`),
  );
  const headers =
    options.headers !== undefined
      ? compactMaybe(options.headers).map((rowInput, idx) =>
          normalizeTableHeaderRowInput(rowInput, `headers[${idx}]`),
        )
      : [];
  const rows =
    options.rows !== undefined
      ? compactMaybe(options.rows).map((rowInput, idx) =>
          normalizeTableRowInput(rowInput, `rows[${idx}]`),
        )
      : [];

  const out: {
    type: "table";
    tableStyle: string;
    columns: readonly TableColumnSpec[];
    headers?: readonly TableHeaderRowSpec[];
    rows?: readonly TableRowSpec[];
    label?: string;
  } = {
    type: "table",
    tableStyle: options.tableStyle,
    columns,
  };
  if (headers.length > 0) out.headers = headers;
  if (rows.length > 0) out.rows = rows;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export type WrapperClipPolicy = "explicit" | "autoOnPositiveRadius";

export function hasBoxWrapperOption(options: BoxWrapperOptions): boolean {
  return (
    options.width !== undefined ||
    options.height !== undefined ||
    options.maxWidth !== undefined ||
    options.aspect !== undefined ||
    options.padding !== undefined ||
    options.fill !== undefined ||
    options.stroke !== undefined ||
    options.radius !== undefined ||
    options.clip !== undefined ||
    options.opacity !== undefined ||
    options.align !== undefined ||
    options.valign !== undefined ||
    options.theme !== undefined
  );
}

export function wrapInBox(
  options: BoxWrapperOptions & { readonly label?: string },
  child: NodeSpec,
  clipPolicy: WrapperClipPolicy,
): BoxSpec {
  const normalizedRadius =
    options.radius !== undefined ? normalizeFiniteNumber(options.radius, "radius") : undefined;
  const effectiveClip =
    options.clip !== undefined
      ? options.clip
      : clipPolicy === "autoOnPositiveRadius" &&
          normalizedRadius !== undefined &&
          normalizedRadius > 0
        ? true
        : undefined;

  const wrapperOptions: {
    width?: number;
    height?: number;
    maxWidth?: number;
    aspect?: number;
    padding?: EdgesInput;
    fill?: FillInput;
    stroke?: BoxStrokeInput;
    radius?: number;
    clip?: boolean;
    opacity?: number;
    align?: Align;
    valign?: Align;
    theme?: string;
    label?: string;
  } = {};

  if (options.width !== undefined) wrapperOptions.width = options.width;
  if (options.height !== undefined) wrapperOptions.height = options.height;
  if (options.maxWidth !== undefined) wrapperOptions.maxWidth = options.maxWidth;
  if (options.aspect !== undefined) wrapperOptions.aspect = options.aspect;
  if (options.padding !== undefined) wrapperOptions.padding = options.padding;
  if (options.fill !== undefined) wrapperOptions.fill = options.fill;
  if (options.stroke !== undefined) wrapperOptions.stroke = options.stroke;
  if (normalizedRadius !== undefined) wrapperOptions.radius = normalizedRadius;
  if (effectiveClip !== undefined) wrapperOptions.clip = effectiveClip;
  if (options.opacity !== undefined) wrapperOptions.opacity = options.opacity;
  if (options.align !== undefined) wrapperOptions.align = options.align;
  if (options.valign !== undefined) wrapperOptions.valign = options.valign;
  if (options.theme !== undefined) wrapperOptions.theme = options.theme;
  if (options.label !== undefined) wrapperOptions.label = options.label;

  return box(wrapperOptions, child);
}

export function image(key: string, options?: ImageLeafOptions): ImageSpec;
export function image(key: string, options?: ImageOptions): ImageSpec | BoxSpec;
export function image(key: string, options?: ImageOptions): ImageSpec | BoxSpec {
  if (options === undefined || !hasBoxWrapperOption(options)) {
    const leaf: {
      type: "image";
      key: string;
      fit?: ImageFit;
      label?: string;
    } = { type: "image", key };
    if (options?.fit !== undefined) leaf.fit = options.fit;
    if (options?.label !== undefined) leaf.label = options.label;
    return leaf;
  }

  const inner: {
    type: "image";
    key: string;
    fit?: ImageFit;
  } = { type: "image", key };
  if (options.fit !== undefined) inner.fit = options.fit;

  return wrapInBox(options, inner, "autoOnPositiveRadius");
}

export function rule(direction: Direction, options: RuleOptions): RuleSpec {
  const out: {
    type: "rule";
    direction: Direction;
    weight: number;
    color: string;
    style?: StrokeStyle;
    label?: string;
  } = {
    type: "rule",
    direction,
    weight: normalizeFiniteNumber(options.weight, "weight"),
    color: options.color,
  };
  if (options.style !== undefined) out.style = options.style;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export function hRule(options: RuleOptions): RuleSpec {
  return rule("horizontal", options);
}

export function vRule(options: RuleOptions): RuleSpec {
  return rule("vertical", options);
}
