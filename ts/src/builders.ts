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
  ArrowHead,
  BoxSpec,
  BoxStrokeSpec,
  BusBranchSpec,
  BusConnectorSpec,
  CellFillSpec,
  ConnectorLabelSpec,
  ConnectorSpec,
  DiagramSpec,
  Direction,
  DocumentMetadata,
  DocumentSpec,
  EdgeConnectorSpec,
  EdgeRouteSpec,
  EdgesSpec,
  ElbowBendSpec,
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
  OffsetSpec,
  PageEntrySpec,
  PageSizeSpec,
  PageSpec,
  PortSide,
  PortSpec,
  RowSpec,
  RuleSpec,
  SolidFillSpec,
  SpanStyleSpec,
  StackSpec,
  StrokeSideSpec,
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
  assertAllowedKeys,
  assertArrayInput,
  assertObjectInput,
  assertObjectWithKeys,
  assertOptionalId,
  assertOptionalObjectWithKeys,
  defineDataProperty,
  formatMapKey,
  getOwnProperty,
  joinAstPath,
  keysOf,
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

export interface SpanOptions extends SpanStyleSpec {
  readonly id?: string;
}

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
  readonly id?: string;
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
  readonly anchor?: string;
  readonly child?: Maybe<NodeSpec>;
}

export interface StackOptions {
  readonly id?: string;
  readonly gap?: number;
  readonly align?: Align;
  readonly justify?: Justify;
  readonly label?: string;
}

export interface RowOptions {
  readonly id?: string;
  readonly gap?: number;
  readonly valign?: Align;
  readonly justify?: Justify;
  readonly label?: string;
}

export interface GridOptions {
  readonly id?: string;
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
  readonly id?: string;
  readonly label?: string;
}

export interface LayerItemOptions {
  readonly align?: Align;
  readonly valign?: Align;
  readonly inset?: EdgesInput;
}

export interface TextOptions {
  readonly id?: string;
  readonly color?: string;
  readonly align?: TextAlign;
  readonly label?: string;
}

export interface ListOptions {
  readonly id?: string;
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
  readonly id?: string;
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
  readonly anchor?: string;
}

export type ImageBoxOptions = BoxWrapperOptions;

interface ImageLeafBaseOptions {
  readonly id?: string;
  readonly fit?: ImageFit;
  readonly label?: string;
}

export type ImageLeafOptions = ImageLeafBaseOptions & {
  readonly [K in keyof ImageBoxOptions]?: never;
};

export type ImageOptions = ImageLeafBaseOptions & ImageBoxOptions;

export interface RuleOptions {
  readonly id?: string;
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly label?: string;
}

export interface SpacerOptions {
  readonly id?: string;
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

export type EdgeRouteInput = "straight" | "elbow" | EdgeRouteSpec;

export interface ConnectorLabelOptions {
  readonly at?: number;
  readonly segment?: number;
  readonly offset?: Partial<OffsetSpec>;
}

export interface ConnectorLabelObjectInput extends ConnectorLabelOptions {
  readonly node: NodeSpec;
}

export type ConnectorLabelInput = NodeSpec | ConnectorLabelObjectInput;

export interface EdgeOptions {
  readonly from: PortSpec;
  readonly to: PortSpec;
  readonly route?: EdgeRouteInput;
  readonly stroke: StrokeSideSpec;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly labels?: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[];
}

export interface BusBranchObjectInput {
  readonly to: PortSpec;
  readonly labels?: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[];
}

export type BusBranchInput = PortSpec | BusBranchObjectInput;

export interface BusOptions {
  readonly from: PortSpec;
  readonly branches: readonly Maybe<BusBranchInput>[];
  readonly bend?: ElbowBendSpec;
  readonly stroke: StrokeSideSpec;
  readonly startArrow?: ArrowHead;
  readonly endArrow?: ArrowHead;
  readonly labels?: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[];
}

export interface DiagramOptions {
  readonly id?: string;
  readonly child?: NodeSpec;
  readonly connectors: readonly Maybe<ConnectorSpec>[];
  readonly label?: string;
}

const PAGE_SIZE_KEYS = keysOf<PageSizeSpec>({ width: true, height: true });
const SPAN_OPTIONS_KEYS = keysOf<SpanOptions>({
  id: true,
  textStyle: true,
  fontRole: true,
  size: true,
  weight: true,
  italic: true,
  letterSpacing: true,
  color: true,
  tnum: true,
});
const DOCUMENT_METADATA_KEYS = keysOf<DocumentMetadata>({
  title: true,
  author: true,
  subject: true,
  keywords: true,
});
const DOCUMENT_OPTIONS_KEYS = keysOf<DocumentOptions>({
  metadata: true,
  defaultPageSize: true,
  themes: true,
  defaultTheme: true,
  pages: true,
});
const PAGE_OPTIONS_KEYS = keysOf<PageOptions>({
  id: true,
  size: true,
  fill: true,
  pageNumber: true,
  bookmark: true,
  theme: true,
  root: true,
});
const BOX_OPTIONS_KEYS = keysOf<BoxOptions>({
  id: true,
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
  label: true,
  anchor: true,
  child: true,
});
const SPACER_OPTIONS_KEYS = keysOf<SpacerOptions>({
  id: true,
  width: true,
  height: true,
  label: true,
});
const FLEX_ITEM_KEYS = keysOf<FlexItemSpec>({ size: true, node: true });
const STACK_OPTIONS_KEYS = keysOf<StackOptions>({
  id: true,
  gap: true,
  align: true,
  justify: true,
  label: true,
});
const ROW_OPTIONS_KEYS = keysOf<RowOptions>({
  id: true,
  gap: true,
  valign: true,
  justify: true,
  label: true,
});
const GRID_ITEM_OPTIONS_KEYS = keysOf<GridItemOptions>({
  col: true,
  row: true,
  colSpan: true,
  rowSpan: true,
});
const GRID_ITEM_SPEC_KEYS = keysOf<GridItemSpec>({
  col: true,
  row: true,
  colSpan: true,
  rowSpan: true,
  node: true,
});
const GRID_OPTIONS_KEYS = keysOf<GridOptions>({
  id: true,
  cols: true,
  columns: true,
  rows: true,
  gap: true,
  colGap: true,
  rowGap: true,
  align: true,
  valign: true,
  label: true,
});
const LAYER_ITEM_OPTIONS_KEYS = keysOf<LayerItemOptions>({
  align: true,
  valign: true,
  inset: true,
});
const LAYER_ITEM_INPUT_KEYS = keysOf<LayerItemInput>({
  align: true,
  valign: true,
  inset: true,
  node: true,
});
const LAYER_OPTIONS_KEYS = keysOf<LayerOptions>({ id: true, label: true });
const TEXT_OPTIONS_KEYS = keysOf<TextOptions>({
  id: true,
  color: true,
  align: true,
  label: true,
});
const LIST_ITEM_OBJECT_KEYS = keysOf<ListItemObjectInput>({
  runs: true,
  children: true,
});
const LIST_OPTIONS_KEYS = keysOf<ListOptions>({
  id: true,
  textStyle: true,
  color: true,
  marker: true,
  markerColor: true,
  markerTextStyle: true,
  indent: true,
  subIndent: true,
  itemGap: true,
  label: true,
  items: true,
});
const TABLE_COLUMN_OPTIONS_KEYS = keysOf<TableColumnOptions>({
  align: true,
  fill: true,
  color: true,
  textStyle: true,
});
const TABLE_COLUMN_INPUT_KEYS = keysOf<TableColumnInput>({
  width: true,
  align: true,
  fill: true,
  color: true,
  textStyle: true,
});
const TABLE_CELL_OPTIONS_KEYS = keysOf<TableCellOptions>({
  colSpan: true,
  align: true,
  valign: true,
  indent: true,
  fill: true,
  color: true,
  textStyle: true,
});
const TABLE_CELL_OBJECT_KEYS = keysOf<TableCellObjectInput>({
  colSpan: true,
  align: true,
  valign: true,
  indent: true,
  fill: true,
  color: true,
  textStyle: true,
  runs: true,
});
const TABLE_HEADER_ROW_OPTIONS_KEYS = keysOf<TableHeaderRowOptions>({ fill: true });
const TABLE_HEADER_ROW_OBJECT_KEYS = keysOf<TableHeaderRowObjectInput>({
  fill: true,
  cells: true,
});
const TABLE_ROW_OPTIONS_KEYS = keysOf<TableRowOptions>({
  kind: true,
  fill: true,
});
const TABLE_ROW_OBJECT_KEYS = keysOf<TableRowObjectInput>({
  kind: true,
  fill: true,
  cells: true,
});
const TABLE_OPTIONS_KEYS = keysOf<TableOptions>({
  id: true,
  tableStyle: true,
  columns: true,
  headers: true,
  rows: true,
  label: true,
});
const IMAGE_OPTIONS_KEYS = keysOf<ImageOptions>({
  id: true,
  fit: true,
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
const RULE_OPTIONS_KEYS = keysOf<RuleOptions>({
  id: true,
  weight: true,
  color: true,
  style: true,
  startArrow: true,
  endArrow: true,
  label: true,
});
const NUMBER_MARKER_OPTIONS_KEYS = keysOf<NumberMarkerOptions>({
  start: true,
  suffix: true,
});
const PORT_SPEC_KEYS = keysOf<PortSpec>({
  anchor: true,
  side: true,
  at: true,
});
const ELBOW_BEND_KEYS = keysOf<{ readonly type: "ratio" | "offset"; readonly value: number }>({
  type: true,
  value: true,
});
const STRAIGHT_ROUTE_KEYS = keysOf<{ readonly type: "straight" }>({ type: true });
const ELBOW_ROUTE_KEYS = keysOf<{ readonly type: "elbow"; readonly bend?: ElbowBendSpec }>({
  type: true,
  bend: true,
});
const CORRIDOR_ROUTE_KEYS = keysOf<{ readonly type: "corridor"; readonly clearance: number }>({
  type: true,
  clearance: true,
});
const OFFSET_KEYS = keysOf<OffsetSpec>({ x: true, y: true });
const CONNECTOR_STROKE_SIDE_KEYS = keysOf<StrokeSideSpec>({
  weight: true,
  color: true,
  style: true,
});
const CONNECTOR_LABEL_OPTIONS_KEYS = keysOf<ConnectorLabelOptions>({
  at: true,
  segment: true,
  offset: true,
});
const CONNECTOR_LABEL_OBJECT_KEYS = keysOf<ConnectorLabelObjectInput>({
  node: true,
  at: true,
  segment: true,
  offset: true,
});
const EDGE_OPTIONS_KEYS = keysOf<EdgeOptions>({
  from: true,
  to: true,
  route: true,
  stroke: true,
  startArrow: true,
  endArrow: true,
  labels: true,
});
const BUS_BRANCH_OBJECT_KEYS = keysOf<BusBranchObjectInput>({
  to: true,
  labels: true,
});
const BUS_OPTIONS_KEYS = keysOf<BusOptions>({
  from: true,
  branches: true,
  bend: true,
  stroke: true,
  startArrow: true,
  endArrow: true,
  labels: true,
});
const DIAGRAM_OPTIONS_KEYS = keysOf<DiagramOptions>({
  id: true,
  child: true,
  connectors: true,
  label: true,
});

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
  return normalizeLinearGradient(options, "", new Set(), "options");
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
  assertOptionalObjectWithKeys(options, NUMBER_MARKER_OPTIONS_KEYS, "numberMarker", "");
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

export function span(options: SpanOptions, runs: InlinesInput): InlineSpec {
  assertObjectWithKeys(options, SPAN_OPTIONS_KEYS, "span", "");
  const id = assertOptionalId(getOwnProperty(options, "id"), "id");
  const rawStyle: {
    textStyle?: string;
    fontRole?: string;
    size?: number;
    weight?: number;
    italic?: boolean;
    letterSpacing?: number;
    color?: string;
    tnum?: boolean;
  } = {};
  if (Object.hasOwn(options, "textStyle") && options.textStyle !== undefined) {
    rawStyle.textStyle = options.textStyle;
  }
  if (Object.hasOwn(options, "fontRole") && options.fontRole !== undefined) {
    rawStyle.fontRole = options.fontRole;
  }
  if (Object.hasOwn(options, "size") && options.size !== undefined) {
    rawStyle.size = options.size;
  }
  if (Object.hasOwn(options, "weight") && options.weight !== undefined) {
    rawStyle.weight = options.weight;
  }
  if (Object.hasOwn(options, "italic") && options.italic !== undefined) {
    rawStyle.italic = options.italic;
  }
  if (Object.hasOwn(options, "letterSpacing") && options.letterSpacing !== undefined) {
    rawStyle.letterSpacing = options.letterSpacing;
  }
  if (Object.hasOwn(options, "color") && options.color !== undefined) {
    rawStyle.color = options.color;
  }
  if (Object.hasOwn(options, "tnum") && options.tnum !== undefined) {
    rawStyle.tnum = options.tnum;
  }
  const hasStyle = Object.keys(rawStyle).length > 0;
  return {
    type: "span",
    ...(id !== undefined ? { id } : {}),
    ...(hasStyle ? { style: normalizeSpanStyle(rawStyle, "style") } : {}),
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
  assertObjectWithKeys(options, DOCUMENT_OPTIONS_KEYS, "document", "");
  assertObjectWithKeys(
    options.defaultPageSize,
    PAGE_SIZE_KEYS,
    "defaultPageSize",
    "defaultPageSize",
  );
  assertObjectInput(options.themes, "themes");
  assertArrayInput(options.pages, "pages");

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
    assertObjectWithKeys(options.metadata, DOCUMENT_METADATA_KEYS, "metadata", "metadata");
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
  assertOptionalObjectWithKeys(options, PAGE_OPTIONS_KEYS, "page", "");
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

  const id = options !== undefined ? assertOptionalId(getOwnProperty(options, "id")) : undefined;
  if (id !== undefined) out.id = id;
  if (options?.size !== undefined) {
    assertObjectWithKeys(options.size, PAGE_SIZE_KEYS, "page size", "size");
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
  assertOptionalObjectWithKeys(options, BOX_OPTIONS_KEYS, "box", "");
  if (options?.child !== undefined && child !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "box cannot specify `child` in both options and the second argument",
    );
  }

  const out: {
    type: "box";
    id?: string;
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
    anchor?: string;
    child?: NodeSpec;
  } = { type: "box" };

  const id = options !== undefined ? assertOptionalId(getOwnProperty(options, "id")) : undefined;
  if (id !== undefined) out.id = id;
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
  if (options?.anchor !== undefined) out.anchor = options.anchor;

  const resolvedChild = normalizeMaybeValue(options?.child !== undefined ? options.child : child);
  if (resolvedChild !== undefined) {
    out.child = resolvedChild;
  }

  return out;
}

export function spacer(options: SpacerOptions): BoxSpec {
  assertObjectWithKeys(options, SPACER_OPTIONS_KEYS, "spacer", "");
  if (options.width === undefined && options.height === undefined) {
    throw new F10Error("INVALID_VALUE", "spacer requires at least one of `width` or `height`");
  }
  const projected: { id?: string; width?: number; height?: number; label?: string } = {};
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) projected.id = id;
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
  const itemPath = `children[${idx}]`;
  assertObjectInput(item, itemPath);
  if (isOwnNodeWrapper(item)) {
    assertAllowedKeys(item, FLEX_ITEM_KEYS, "flex item", itemPath);
    if (item.size === undefined) {
      return { size: { type: "auto" }, node: item.node };
    }
    return {
      size: normalizeSlotSize(item.size, `${itemPath}.size`),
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
  assertObjectWithKeys(optionsOrChildren, STACK_OPTIONS_KEYS, "stack", "");
  if (maybeChildren !== undefined) {
    assertArrayInput(maybeChildren, "children");
  }
  const options = optionsOrChildren;
  const out: {
    type: "stack";
    id?: string;
    gap?: number;
    align?: Align;
    justify?: Justify;
    label?: string;
    children: readonly FlexItemSpec[];
  } = {
    type: "stack",
    children: compactMaybe(maybeChildren ?? []).map(normalizeFlexChild),
  };
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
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
  assertObjectWithKeys(optionsOrChildren, ROW_OPTIONS_KEYS, "row", "");
  if (maybeChildren !== undefined) {
    assertArrayInput(maybeChildren, "children");
  }
  const options = optionsOrChildren;
  const out: {
    type: "row";
    id?: string;
    gap?: number;
    valign?: Align;
    justify?: Justify;
    label?: string;
    children: readonly FlexItemSpec[];
  } = {
    type: "row",
    children: compactMaybe(maybeChildren ?? []).map(normalizeFlexChild),
  };
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
  if (options.gap !== undefined) out.gap = normalizeFiniteNumber(options.gap, "gap");
  if (options.valign !== undefined) out.valign = options.valign;
  if (options.justify !== undefined) out.justify = options.justify;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export function gridItem(options: GridItemOptions, node: NodeSpec): GridItemSpec {
  assertObjectWithKeys(options, GRID_ITEM_OPTIONS_KEYS, "gridItem", "");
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
  const itemPath = `children[${idx}]`;
  assertObjectInput(item, itemPath);
  if (isOwnNodeWrapper(item)) {
    assertAllowedKeys(item, GRID_ITEM_SPEC_KEYS, "grid item", itemPath);
    const out: {
      col?: number;
      row?: number;
      colSpan?: number;
      rowSpan?: number;
      node: NodeSpec;
    } = { node: item.node };
    if (item.col !== undefined) out.col = normalizeFiniteNumber(item.col, `${itemPath}.col`);
    if (item.row !== undefined) out.row = normalizeFiniteNumber(item.row, `${itemPath}.row`);
    if (item.colSpan !== undefined) {
      out.colSpan = normalizeFiniteNumber(item.colSpan, `${itemPath}.colSpan`);
    }
    if (item.rowSpan !== undefined) {
      out.rowSpan = normalizeFiniteNumber(item.rowSpan, `${itemPath}.rowSpan`);
    }
    return out;
  }
  return { node: item };
}

const MAX_GRID_COLS = 10_000;

export function grid(options: GridOptions, children?: readonly Maybe<GridChildInput>[]): GridSpec {
  assertObjectWithKeys(options, GRID_OPTIONS_KEYS, "grid", "");
  if (children !== undefined) {
    assertArrayInput(children, "children");
  }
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
    assertArrayInput(options.columns, "columns");
    columns = mapDense(options.columns, (track, idx) => {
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
    id?: string;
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

  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
  if (options.rows !== undefined) {
    assertArrayInput(options.rows, "rows");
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
  assertObjectWithKeys(options, LAYER_ITEM_OPTIONS_KEYS, "layerItem", "");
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
  const itemPath = `children[${idx}]`;
  assertObjectInput(item, itemPath);
  if (isOwnNodeWrapper(item)) {
    assertAllowedKeys(item, LAYER_ITEM_INPUT_KEYS, "layer item", itemPath);
    const out: {
      align?: Align;
      valign?: Align;
      inset?: EdgesSpec;
      node: NodeSpec;
    } = { node: item.node };
    if (item.align !== undefined) out.align = item.align;
    if (item.valign !== undefined) out.valign = item.valign;
    if (item.inset !== undefined) {
      out.inset = normalizeEdgesInput(item.inset, `${itemPath}.inset`);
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
  assertObjectWithKeys(optionsOrChildren, LAYER_OPTIONS_KEYS, "layer", "");
  if (maybeChildren !== undefined) {
    assertArrayInput(maybeChildren, "children");
  }
  const out: {
    type: "layer";
    id?: string;
    label?: string;
    children: readonly LayerItemSpec[];
  } = {
    type: "layer",
    children: compactMaybe(maybeChildren ?? []).map(normalizeLayerChild),
  };
  const id = assertOptionalId(getOwnProperty(optionsOrChildren, "id"));
  if (id !== undefined) out.id = id;
  if (optionsOrChildren.label !== undefined) out.label = optionsOrChildren.label;
  return out;
}

// ---------------------------------------------------------------------------
// Leaf builders: text, list, table, image, rule
// ---------------------------------------------------------------------------

export function text(textStyle: string, runs: InlinesInput, options?: TextOptions): TextSpec {
  assertOptionalObjectWithKeys(options, TEXT_OPTIONS_KEYS, "text", "");
  const out: {
    type: "text";
    id?: string;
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
  const id = options !== undefined ? assertOptionalId(getOwnProperty(options, "id")) : undefined;
  if (id !== undefined) out.id = id;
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
  assertObjectInput(input, itemPath);
  if (isOwnTaggedInline(input)) {
    return { runs: [normalizeInline(input, `${itemPath}.runs[0]`)] };
  }
  assertAllowedKeys(input, LIST_ITEM_OBJECT_KEYS, "list item", itemPath);
  const runs = normalizeInlinesInput(input.runs, `${itemPath}.runs`);
  if (input.children !== undefined) {
    assertArrayInput(input.children, `${itemPath}.children`);
  }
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
  if (children !== undefined) {
    assertArrayInput(children, "children");
  }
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
  assertObjectWithKeys(options, LIST_OPTIONS_KEYS, "list", "");
  if (options.items !== undefined && items !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "list cannot specify `items` in both options and the second argument",
    );
  }
  if (options.items !== undefined) {
    assertArrayInput(options.items, "items");
  } else if (items !== undefined) {
    assertArrayInput(items, "items");
  }

  const rawItems = options.items ?? items ?? [];
  const normalizedItems = compactMaybe(rawItems).map((item, idx) =>
    normalizeListItemInput(item, `items[${idx}]`),
  );

  const out: {
    type: "list";
    id?: string;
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
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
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
  assertObjectWithKeys(col, TABLE_COLUMN_INPUT_KEYS, "table column", astPath);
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
  assertOptionalObjectWithKeys(options, TABLE_COLUMN_OPTIONS_KEYS, "tableColumn", "");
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
  assertObjectWithKeys(input, TABLE_CELL_OBJECT_KEYS, "table cell", cellPath);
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
  assertObjectInput(input, cellPath);
  if (isOwnTaggedInline(input)) {
    return { runs: [normalizeInline(input, `${cellPath}.runs[0]`)] };
  }
  return normalizeTableCellObjectInput(input, cellPath);
}

export function tableCell(runs: InlinesInput, options?: TableCellOptions): TableCellSpec {
  assertOptionalObjectWithKeys(options, TABLE_CELL_OPTIONS_KEYS, "tableCell", "");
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
  assertObjectWithKeys(input, TABLE_HEADER_ROW_OBJECT_KEYS, "table header row", rowPath);
  assertArrayInput(input.cells, `${rowPath}.cells`);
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
  assertArrayInput(cells, "cells");
  assertOptionalObjectWithKeys(options, TABLE_HEADER_ROW_OPTIONS_KEYS, "tableHeaderRow", "");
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
  assertObjectWithKeys(input, TABLE_ROW_OBJECT_KEYS, "table row", rowPath);
  assertArrayInput(input.cells, `${rowPath}.cells`);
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
  assertArrayInput(cells, "cells");
  assertOptionalObjectWithKeys(options, TABLE_ROW_OPTIONS_KEYS, "tableRow", "");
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
  assertObjectWithKeys(options, TABLE_OPTIONS_KEYS, "table", "");
  assertArrayInput(options.columns, "columns");
  if (options.headers !== undefined) {
    assertArrayInput(options.headers, "headers");
  }
  if (options.rows !== undefined) {
    assertArrayInput(options.rows, "rows");
  }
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
    id?: string;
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
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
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
    options.theme !== undefined ||
    options.anchor !== undefined
  );
}

export function wrapInBox(
  options: BoxWrapperOptions & { readonly id?: string; readonly label?: string },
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
    id?: string;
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
    anchor?: string;
  } = {};

  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) wrapperOptions.id = id;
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
  if (options.anchor !== undefined) wrapperOptions.anchor = options.anchor;

  return box(wrapperOptions, child);
}

export function image(key: string, options?: ImageLeafOptions): ImageSpec;
export function image(key: string, options?: ImageOptions): ImageSpec | BoxSpec;
export function image(key: string, options?: ImageOptions): ImageSpec | BoxSpec {
  assertOptionalObjectWithKeys(options, IMAGE_OPTIONS_KEYS, "image", "");
  if (options === undefined || !hasBoxWrapperOption(options)) {
    const leaf: {
      type: "image";
      id?: string;
      key: string;
      fit?: ImageFit;
      label?: string;
    } = { type: "image", key };
    const id = options !== undefined ? assertOptionalId(getOwnProperty(options, "id")) : undefined;
    if (id !== undefined) leaf.id = id;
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
  assertObjectWithKeys(options, RULE_OPTIONS_KEYS, "rule", "");
  const out: {
    type: "rule";
    id?: string;
    direction: Direction;
    weight: number;
    color: string;
    style?: StrokeStyle;
    startArrow?: ArrowHead;
    endArrow?: ArrowHead;
    label?: string;
  } = {
    type: "rule",
    direction,
    weight: normalizeFiniteNumber(options.weight, "weight"),
    color: options.color,
  };
  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
  if (options.style !== undefined) out.style = options.style;
  if (options.startArrow !== undefined) out.startArrow = options.startArrow;
  if (options.endArrow !== undefined) out.endArrow = options.endArrow;
  if (options.label !== undefined) out.label = options.label;
  return out;
}

export function hRule(options: RuleOptions): RuleSpec {
  return rule("horizontal", options);
}

export function vRule(options: RuleOptions): RuleSpec {
  return rule("vertical", options);
}

// ---------------------------------------------------------------------------
// Diagram & connector builders
// ---------------------------------------------------------------------------

function isPortSide(value: unknown): value is PortSide {
  return value === "top" || value === "right" || value === "bottom" || value === "left";
}

function isStrokeStyle(value: unknown): value is StrokeStyle {
  return value === "solid" || value === "dashed" || value === "dotted";
}

function isArrowHead(value: unknown): value is ArrowHead {
  return value === "none" || value === "triangle";
}

function normalizeUnknownFiniteNumber(value: unknown, astPath: string): number {
  if (typeof value !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: expected finite f32 number, got ${typeof value}`,
      { astPath },
    );
  }
  return normalizeFiniteNumber(value, astPath);
}

function normalizePortSpec(input: unknown, astPath: string): PortSpec {
  assertObjectWithKeys(input, PORT_SPEC_KEYS, "port", astPath);
  const rawAnchor = getOwnProperty(input, "anchor");
  if (typeof rawAnchor !== "string") {
    const anchorPath = joinAstPath(astPath, "anchor");
    throw new F10Error("INVALID_VALUE", `invalid value at \`${anchorPath}\`: expected string`, {
      astPath: anchorPath,
    });
  }
  const rawSide = getOwnProperty(input, "side");
  if (!isPortSide(rawSide)) {
    const sidePath = joinAstPath(astPath, "side");
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${sidePath}\`: expected "top" | "right" | "bottom" | "left"`,
      { astPath: sidePath },
    );
  }
  const rawAt = getOwnProperty(input, "at");
  if (rawAt !== undefined) {
    return {
      anchor: rawAnchor,
      side: rawSide,
      at: normalizeUnknownFiniteNumber(rawAt, joinAstPath(astPath, "at")),
    };
  }
  return { anchor: rawAnchor, side: rawSide };
}

function normalizeElbowBend(input: unknown, astPath: string): ElbowBendSpec {
  assertObjectWithKeys(input, ELBOW_BEND_KEYS, "elbow bend", astPath);
  const rawType = getOwnProperty(input, "type");
  if (rawType !== "ratio" && rawType !== "offset") {
    const typePath = joinAstPath(astPath, "type");
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${typePath}\`: expected "ratio" | "offset"`,
      { astPath: typePath },
    );
  }
  const value = normalizeUnknownFiniteNumber(
    getOwnProperty(input, "value"),
    joinAstPath(astPath, "value"),
  );
  return { type: rawType, value };
}

function normalizeEdgeRouteInput(input: unknown, astPath: string): EdgeRouteSpec {
  if (input === "straight") {
    return { type: "straight" };
  }
  if (input === "elbow") {
    return { type: "elbow" };
  }
  assertObjectInput(input, astPath);
  const rawType = getOwnProperty(input, "type");
  if (rawType === "straight") {
    assertAllowedKeys(input, STRAIGHT_ROUTE_KEYS, "straight route", astPath);
    return { type: "straight" };
  }
  if (rawType === "elbow") {
    assertAllowedKeys(input, ELBOW_ROUTE_KEYS, "elbow route", astPath);
    const rawBend = getOwnProperty(input, "bend");
    if (rawBend !== undefined) {
      return { type: "elbow", bend: normalizeElbowBend(rawBend, joinAstPath(astPath, "bend")) };
    }
    return { type: "elbow" };
  }
  if (rawType === "corridor") {
    assertAllowedKeys(input, CORRIDOR_ROUTE_KEYS, "corridor route", astPath);
    const clearance = normalizeUnknownFiniteNumber(
      getOwnProperty(input, "clearance"),
      joinAstPath(astPath, "clearance"),
    );
    return { type: "corridor", clearance };
  }
  const typePath = joinAstPath(astPath, "type");
  throw new F10Error(
    "INVALID_VALUE",
    `invalid value at \`${typePath}\`: expected "straight" | "elbow" | "corridor"`,
    { astPath: typePath },
  );
}

function normalizeConnectorStrokeSide(input: unknown, astPath: string): StrokeSideSpec {
  assertObjectWithKeys(input, CONNECTOR_STROKE_SIDE_KEYS, "connector stroke", astPath);
  const weight = normalizeUnknownFiniteNumber(
    getOwnProperty(input, "weight"),
    joinAstPath(astPath, "weight"),
  );
  const rawColor = getOwnProperty(input, "color");
  if (typeof rawColor !== "string") {
    const colorPath = joinAstPath(astPath, "color");
    throw new F10Error("INVALID_VALUE", `invalid value at \`${colorPath}\`: expected string`, {
      astPath: colorPath,
    });
  }
  const rawStyle = getOwnProperty(input, "style");
  if (rawStyle !== undefined && !isStrokeStyle(rawStyle)) {
    const stylePath = joinAstPath(astPath, "style");
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${stylePath}\`: expected "solid" | "dashed" | "dotted"`,
      { astPath: stylePath },
    );
  }
  return rawStyle !== undefined
    ? { weight, color: rawColor, style: rawStyle }
    : { weight, color: rawColor };
}

function normalizeOffsetInput(input: unknown, astPath: string): OffsetSpec {
  assertObjectWithKeys(input, OFFSET_KEYS, "offset", astPath);
  const rawX = getOwnProperty(input, "x");
  const rawY = getOwnProperty(input, "y");
  const x = rawX !== undefined ? normalizeUnknownFiniteNumber(rawX, joinAstPath(astPath, "x")) : 0;
  const y = rawY !== undefined ? normalizeUnknownFiniteNumber(rawY, joinAstPath(astPath, "y")) : 0;
  return { x, y };
}

const MAX_U32 = 0xffff_ffff;

function normalizeConnectorLabelParts(
  options: object,
  node: NodeSpec,
  astPath: string,
): ConnectorLabelSpec {
  assertObjectInput(node, joinAstPath(astPath, "node"));
  const out: {
    node: NodeSpec;
    at?: number;
    segment?: number;
    offset?: OffsetSpec;
  } = { node };

  const rawAt = getOwnProperty(options, "at");
  if (rawAt !== undefined) {
    out.at = normalizeUnknownFiniteNumber(rawAt, joinAstPath(astPath, "at"));
  }
  const rawSegment = getOwnProperty(options, "segment");
  if (rawSegment !== undefined) {
    const segmentPath = joinAstPath(astPath, "segment");
    if (
      typeof rawSegment !== "number" ||
      !Number.isFinite(rawSegment) ||
      !Number.isInteger(rawSegment) ||
      rawSegment < 0 ||
      rawSegment > MAX_U32
    ) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid value at \`${segmentPath}\`: expected non-negative u32 integer`,
        { astPath: segmentPath },
      );
    }
    out.segment = rawSegment === 0 ? 0 : rawSegment;
  }
  const rawOffset = getOwnProperty(options, "offset");
  if (rawOffset !== undefined) {
    out.offset = normalizeOffsetInput(rawOffset, joinAstPath(astPath, "offset"));
  }
  return out;
}

function normalizeConnectorLabelInput(
  input: ConnectorLabelInput,
  labelPath: string,
): ConnectorLabelSpec {
  assertObjectInput(input, labelPath);
  if (isOwnNodeWrapper(input)) {
    assertAllowedKeys(input, CONNECTOR_LABEL_OBJECT_KEYS, "connector label", labelPath);
    return normalizeConnectorLabelParts(input, input.node, labelPath);
  }
  const rawType = getOwnProperty(input, "type");
  if (typeof rawType !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${labelPath}\`: expected NodeSpec or { node, ... } connector label object`,
      { astPath: labelPath },
    );
  }
  return { node: input };
}

export function port(anchor: string, side: PortSide, at?: number): PortSpec {
  if (typeof anchor !== "string") {
    throw new F10Error("INVALID_VALUE", "invalid value at `anchor`: expected string", {
      astPath: "anchor",
    });
  }
  if (!isPortSide(side)) {
    throw new F10Error(
      "INVALID_VALUE",
      'invalid value at `side`: expected "top" | "right" | "bottom" | "left"',
      { astPath: "side" },
    );
  }
  if (at !== undefined) {
    return { anchor, side, at: normalizeFiniteNumber(at, "at") };
  }
  return { anchor, side };
}

export function ratioBend(value: number): ElbowBendSpec {
  return { type: "ratio", value: normalizeFiniteNumber(value, "value") };
}

export function offsetBend(value: number): ElbowBendSpec {
  return { type: "offset", value: normalizeFiniteNumber(value, "value") };
}

export function elbowRoute(bend?: ElbowBendSpec): EdgeRouteSpec {
  if (bend === undefined) {
    return { type: "elbow" };
  }
  return { type: "elbow", bend: normalizeElbowBend(bend, "bend") };
}

export function corridorRoute(clearance: number): EdgeRouteSpec {
  return { type: "corridor", clearance: normalizeFiniteNumber(clearance, "clearance") };
}

export function connectorLabel(options: ConnectorLabelOptions, node: NodeSpec): ConnectorLabelSpec {
  assertObjectWithKeys(options, CONNECTOR_LABEL_OPTIONS_KEYS, "connectorLabel", "");
  return normalizeConnectorLabelParts(options, node, "");
}

function normalizeConnectorLabelsOption(
  labelsInput: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[] | undefined,
  labelsPath: string,
): readonly ConnectorLabelSpec[] | undefined {
  if (labelsInput === undefined) {
    return undefined;
  }
  const normalizedLabels = isReadonlyArray(labelsInput)
    ? compactMaybe(labelsInput).map((item, idx) =>
        normalizeConnectorLabelInput(item, `${labelsPath}[${idx}]`),
      )
    : [normalizeConnectorLabelInput(labelsInput, `${labelsPath}[0]`)];
  return normalizedLabels.length > 0 ? normalizedLabels : undefined;
}

function normalizeOptionalArrowHead(
  options: object,
  key: "startArrow" | "endArrow",
): ArrowHead | undefined {
  const rawArrow = getOwnProperty(options, key);
  if (rawArrow === undefined) {
    return undefined;
  }
  if (!isArrowHead(rawArrow)) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${key}\`: expected "none" | "triangle"`,
      {
        astPath: key,
      },
    );
  }
  return rawArrow;
}

function isOwnBusBranchObject(value: BusBranchInput): value is BusBranchObjectInput {
  return Object.hasOwn(value, "to");
}

function normalizeBusBranchInput(input: BusBranchInput, branchPath: string): BusBranchSpec {
  assertObjectInput(input, branchPath);
  if (isOwnBusBranchObject(input)) {
    assertAllowedKeys(input, BUS_BRANCH_OBJECT_KEYS, "bus branch", branchPath);
    const to = normalizePortSpec(getOwnProperty(input, "to"), joinAstPath(branchPath, "to"));
    const labels = Object.hasOwn(input, "labels")
      ? normalizeConnectorLabelsOption(input.labels, joinAstPath(branchPath, "labels"))
      : undefined;
    return labels !== undefined ? { to, labels } : { to };
  }
  return { to: normalizePortSpec(input, branchPath) };
}

export function edge(options: EdgeOptions): EdgeConnectorSpec {
  assertObjectWithKeys(options, EDGE_OPTIONS_KEYS, "edge", "");
  const from = normalizePortSpec(getOwnProperty(options, "from"), "from");
  const to = normalizePortSpec(getOwnProperty(options, "to"), "to");
  const stroke = normalizeConnectorStrokeSide(getOwnProperty(options, "stroke"), "stroke");

  const out: {
    type: "edge";
    from: PortSpec;
    to: PortSpec;
    route?: EdgeRouteSpec;
    stroke: StrokeSideSpec;
    startArrow?: ArrowHead;
    endArrow?: ArrowHead;
    labels?: readonly ConnectorLabelSpec[];
  } = {
    type: "edge",
    from,
    to,
    stroke,
  };

  const rawRoute = getOwnProperty(options, "route");
  if (rawRoute !== undefined) {
    out.route = normalizeEdgeRouteInput(rawRoute, "route");
  }
  const startArrow = normalizeOptionalArrowHead(options, "startArrow");
  if (startArrow !== undefined) {
    out.startArrow = startArrow;
  }
  const endArrow = normalizeOptionalArrowHead(options, "endArrow");
  if (endArrow !== undefined) {
    out.endArrow = endArrow;
  }
  if (Object.hasOwn(options, "labels")) {
    const normalizedLabels = normalizeConnectorLabelsOption(options.labels, "labels");
    if (normalizedLabels !== undefined) {
      out.labels = normalizedLabels;
    }
  }
  return out;
}

export function busBranch(
  to: PortSpec,
  labels?: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[],
): BusBranchSpec {
  const normalizedTo = normalizePortSpec(to, "to");
  const normalizedLabels = normalizeConnectorLabelsOption(labels, "labels");
  return normalizedLabels !== undefined
    ? { to: normalizedTo, labels: normalizedLabels }
    : { to: normalizedTo };
}

export function bus(options: BusOptions): BusConnectorSpec {
  assertObjectWithKeys(options, BUS_OPTIONS_KEYS, "bus", "");
  const from = normalizePortSpec(getOwnProperty(options, "from"), "from");
  if (!Object.hasOwn(options, "branches")) {
    throw new F10Error("INVALID_VALUE", "invalid value at `branches`: expected array", {
      astPath: "branches",
    });
  }
  assertArrayInput(options.branches, "branches");
  const branches = compactMaybe(options.branches).map((branch, idx) =>
    normalizeBusBranchInput(branch, `branches[${idx}]`),
  );
  const rawBend = getOwnProperty(options, "bend");
  const bend = rawBend !== undefined ? normalizeElbowBend(rawBend, "bend") : undefined;
  const stroke = normalizeConnectorStrokeSide(getOwnProperty(options, "stroke"), "stroke");
  const startArrow = normalizeOptionalArrowHead(options, "startArrow");
  const endArrow = normalizeOptionalArrowHead(options, "endArrow");
  const labels = Object.hasOwn(options, "labels")
    ? normalizeConnectorLabelsOption(options.labels, "labels")
    : undefined;

  const out: {
    type: "bus";
    from: PortSpec;
    branches: readonly BusBranchSpec[];
    bend?: ElbowBendSpec;
    stroke: StrokeSideSpec;
    startArrow?: ArrowHead;
    endArrow?: ArrowHead;
    labels?: readonly ConnectorLabelSpec[];
  } = {
    type: "bus",
    from,
    branches,
    ...(bend !== undefined ? { bend } : {}),
    stroke,
    ...(startArrow !== undefined ? { startArrow } : {}),
    ...(endArrow !== undefined ? { endArrow } : {}),
    ...(labels !== undefined ? { labels } : {}),
  };
  return out;
}

export function diagram(options: DiagramOptions, child?: NodeSpec): DiagramSpec {
  assertObjectWithKeys(options, DIAGRAM_OPTIONS_KEYS, "diagram", "");
  const hasOptionChild = Object.hasOwn(options, "child") && options.child !== undefined;
  if (hasOptionChild && child !== undefined) {
    throw new F10Error(
      "INVALID_VALUE",
      "diagram cannot specify `child` in both options and the second argument",
    );
  }
  const resolvedChild = hasOptionChild ? options.child : child;
  assertObjectInput(resolvedChild, "child");

  if (!Object.hasOwn(options, "connectors")) {
    throw new F10Error("INVALID_VALUE", "invalid value at `connectors`: expected array", {
      astPath: "connectors",
    });
  }
  assertArrayInput(options.connectors, "connectors");
  const connectors = compactMaybe(options.connectors).map((conn, idx) => {
    assertObjectInput(conn, `connectors[${idx}]`);
    return conn;
  });

  const out: {
    type: "diagram";
    id?: string;
    child: NodeSpec;
    connectors: readonly ConnectorSpec[];
    label?: string;
  } = {
    type: "diagram",
    child: resolvedChild,
    connectors,
  };

  const id = assertOptionalId(getOwnProperty(options, "id"));
  if (id !== undefined) out.id = id;
  const rawLabel = getOwnProperty(options, "label");
  if (rawLabel !== undefined) {
    if (typeof rawLabel !== "string") {
      throw new F10Error("INVALID_VALUE", "invalid value at `label`: expected string", {
        astPath: "label",
      });
    }
    out.label = rawLabel;
  }
  return out;
}
