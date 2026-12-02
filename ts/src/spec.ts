/**
 * Canonical readonly `DocumentSpec` AST DTOs mirroring `crates/f10-core/src/spec/` 1:1.
 */

export type Align = "start" | "center" | "end" | "stretch";

export type TextAlign = "start" | "center" | "end";

export type Justify = "start" | "center" | "end" | "space-between";

export type Direction = "horizontal" | "vertical";

export type StrokeStyle = "solid" | "dashed" | "dotted";

export type ImageFit = "contain" | "cover" | "fill";

export type TableRowKind = "data" | "section" | "subtotal" | "total";

export interface GradientPointSpec {
  readonly x: number;
  readonly y: number;
}

export interface GradientStopSpec {
  readonly offset: number;
  readonly color: string;
}

export interface SolidFillSpec {
  readonly type: "solid";
  readonly color: string;
}

export interface LinearGradientFillSpec {
  readonly type: "linearGradient";
  readonly start: GradientPointSpec;
  readonly end: GradientPointSpec;
  readonly stops: readonly GradientStopSpec[];
}

export type FillSpec = SolidFillSpec | LinearGradientFillSpec;

export interface EdgesSpec {
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
}

export interface StrokeSideSpec {
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
}

export interface BoxStrokeSpec {
  readonly top?: StrokeSideSpec;
  readonly right?: StrokeSideSpec;
  readonly bottom?: StrokeSideSpec;
  readonly left?: StrokeSideSpec;
}

export type SlotSizeSpec =
  | { readonly type: "auto" }
  | { readonly type: "flex"; readonly weight: number };

export interface FlexItemSpec {
  readonly size?: SlotSizeSpec;
  readonly node: NodeSpec;
}

export type GridColumnTrackSpec =
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number };

export type GridRowTrackSpec =
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number }
  | { readonly type: "auto" };

export interface GridItemSpec {
  readonly col?: number;
  readonly row?: number;
  readonly colSpan?: number;
  readonly rowSpan?: number;
  readonly node: NodeSpec;
}

export interface LayerItemSpec {
  readonly align?: Align;
  readonly valign?: Align;
  readonly inset?: EdgesSpec;
  readonly node: NodeSpec;
}

export interface SpanStyleSpec {
  readonly fontRole?: string;
  readonly size?: number;
  readonly weight?: number;
  readonly italic?: boolean;
  readonly letterSpacing?: number;
  readonly color?: string;
  readonly tnum?: boolean;
}

export type InlineSpec =
  | { readonly type: "text"; readonly text: string }
  | { readonly type: "strong"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "emph"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "sup"; readonly runs: readonly InlineSpec[] }
  | { readonly type: "link"; readonly href: string; readonly runs: readonly InlineSpec[] }
  | { readonly type: "span"; readonly style: SpanStyleSpec; readonly runs: readonly InlineSpec[] }
  | { readonly type: "pageNumber" }
  | { readonly type: "totalPages" }
  | { readonly type: "pageRef"; readonly targetId: string };

export interface BoxSpec {
  readonly type: "box";
  readonly width?: number;
  readonly height?: number;
  readonly maxWidth?: number;
  readonly aspect?: number;
  readonly padding?: EdgesSpec;
  readonly fill?: FillSpec;
  readonly stroke?: BoxStrokeSpec;
  readonly radius?: number;
  readonly clip?: boolean;
  readonly opacity?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly theme?: string;
  readonly label?: string;
  readonly child?: NodeSpec;
}

export interface StackSpec {
  readonly type: "stack";
  readonly gap?: number;
  readonly align?: Align;
  readonly justify?: Justify;
  readonly label?: string;
  readonly children: readonly FlexItemSpec[];
}

export interface RowSpec {
  readonly type: "row";
  readonly gap?: number;
  readonly valign?: Align;
  readonly justify?: Justify;
  readonly label?: string;
  readonly children: readonly FlexItemSpec[];
}

export interface GridSpec {
  readonly type: "grid";
  readonly columns: readonly GridColumnTrackSpec[];
  readonly rows?: readonly GridRowTrackSpec[];
  readonly colGap?: number;
  readonly rowGap?: number;
  readonly align?: Align;
  readonly valign?: Align;
  readonly label?: string;
  readonly children: readonly GridItemSpec[];
}

export interface LayerSpec {
  readonly type: "layer";
  readonly label?: string;
  readonly children: readonly LayerItemSpec[];
}

export interface TextSpec {
  readonly type: "text";
  readonly textStyle: string;
  readonly color?: string;
  readonly align?: TextAlign;
  readonly label?: string;
  readonly runs: readonly InlineSpec[];
}

export type ListMarkerSpec =
  | { readonly type: "disc"; readonly size: number }
  | { readonly type: "square"; readonly size: number }
  | { readonly type: "dash"; readonly width: number; readonly thickness: number }
  | { readonly type: "number"; readonly start?: number; readonly suffix?: string };

export interface ListItemSpec {
  readonly runs: readonly InlineSpec[];
  readonly children?: readonly ListItemSpec[];
}

export interface ListSpec {
  readonly type: "list";
  readonly textStyle: string;
  readonly color?: string;
  readonly marker: ListMarkerSpec;
  readonly markerColor?: string;
  readonly markerTextStyle?: string;
  readonly indent: number;
  readonly subIndent: number;
  readonly itemGap?: number;
  readonly label?: string;
  readonly items: readonly ListItemSpec[];
}

export type TableBorderSpec =
  | { readonly type: "solid"; readonly weight: number; readonly color: string }
  | { readonly type: "dashed"; readonly weight: number; readonly color: string }
  | { readonly type: "dotted"; readonly weight: number; readonly color: string }
  | {
      readonly type: "double";
      readonly weight: number;
      readonly gap: number;
      readonly color: string;
    };

export type TableColumnWidthSpec =
  | { readonly type: "auto" }
  | { readonly type: "pt"; readonly value: number }
  | { readonly type: "fr"; readonly weight: number };

export interface TableColumnSpec {
  readonly width: TableColumnWidthSpec;
  readonly align?: TextAlign;
  readonly fill?: FillSpec;
}

export type CellFillSpec = { readonly type: "none" } | SolidFillSpec | LinearGradientFillSpec;

export interface TableCellSpec {
  readonly colSpan?: number;
  readonly align?: TextAlign;
  readonly valign?: TextAlign;
  readonly indent?: number;
  readonly fill?: CellFillSpec;
  readonly color?: string;
  readonly textStyle?: string;
  readonly runs: readonly InlineSpec[];
}

export interface TableHeaderRowSpec {
  readonly fill?: FillSpec;
  readonly cells: readonly TableCellSpec[];
}

export interface TableRowSpec {
  readonly kind?: TableRowKind;
  readonly fill?: FillSpec;
  readonly cells: readonly TableCellSpec[];
}

export interface TableSpec {
  readonly type: "table";
  readonly tableStyle: string;
  readonly columns: readonly TableColumnSpec[];
  readonly headers?: readonly TableHeaderRowSpec[];
  readonly rows?: readonly TableRowSpec[];
  readonly label?: string;
}

export interface ImageSpec {
  readonly type: "image";
  readonly key: string;
  readonly fit?: ImageFit;
  readonly label?: string;
}

export interface RuleSpec {
  readonly type: "rule";
  readonly direction: Direction;
  readonly weight: number;
  readonly color: string;
  readonly style?: StrokeStyle;
  readonly label?: string;
}

export type NodeSpec =
  | BoxSpec
  | StackSpec
  | RowSpec
  | GridSpec
  | LayerSpec
  | TextSpec
  | ListSpec
  | TableSpec
  | ImageSpec
  | RuleSpec;

export interface TextStyleSpec {
  readonly fontRole: string;
  readonly size: number;
  readonly weight: number;
  readonly italic?: boolean;
  readonly leading: number;
  readonly letterSpacing?: number;
  readonly color: string;
  readonly strongWeight?: number;
  readonly strongColor?: string;
  readonly linkColor?: string;
  readonly linkUnderline?: boolean;
  readonly tnum?: boolean;
}

export interface TableStyleSpec {
  readonly cellPadding: EdgesSpec;
  readonly headerPadding?: EdgesSpec;
  readonly valign?: TextAlign;
  readonly headerValign?: TextAlign;
  readonly sectionValign?: TextAlign;
  readonly subtotalValign?: TextAlign;
  readonly totalValign?: TextAlign;
  readonly textStyle: string;
  readonly headerTextStyle?: string;
  readonly sectionTextStyle?: string;
  readonly subtotalTextStyle?: string;
  readonly totalTextStyle?: string;
  readonly baseFill?: FillSpec;
  readonly headerFill?: FillSpec;
  readonly stripeFill?: FillSpec;
  readonly sectionFill?: FillSpec;
  readonly subtotalFill?: FillSpec;
  readonly totalFill?: FillSpec;
  readonly topRule?: TableBorderSpec;
  readonly bottomRule?: TableBorderSpec;
  readonly headerRowRule?: TableBorderSpec;
  readonly headerBottom?: TableBorderSpec;
  readonly rowRule?: TableBorderSpec;
  readonly sectionTop?: TableBorderSpec;
  readonly sectionBottom?: TableBorderSpec;
  readonly subtotalTop?: TableBorderSpec;
  readonly subtotalBottom?: TableBorderSpec;
  readonly totalTop?: TableBorderSpec;
  readonly totalBottom?: TableBorderSpec;
  readonly colRule?: TableBorderSpec;
}

export interface ThemeSpec {
  readonly colors: Readonly<Record<string, string>>;
  readonly fonts: Readonly<Record<string, readonly string[]>>;
  readonly textStyles: Readonly<Record<string, TextStyleSpec>>;
  readonly tableStyles: Readonly<Record<string, TableStyleSpec>>;
}

export interface DocumentMetadata {
  readonly title?: string;
  readonly author?: string;
  readonly subject?: string;
  readonly keywords?: readonly string[];
}

export interface PageSizeSpec {
  readonly width: number;
  readonly height: number;
}

export interface PageSpec {
  readonly type: "page";
  readonly id?: string;
  readonly size?: PageSizeSpec;
  readonly fill?: FillSpec;
  readonly pageNumber?: string;
  readonly bookmark?: string;
  readonly theme?: string;
  readonly root?: NodeSpec;
}

export type PageEntrySpec = PageSpec;

export interface DocumentSpec {
  readonly metadata?: DocumentMetadata;
  readonly defaultPageSize: PageSizeSpec;
  readonly themes: Readonly<Record<string, ThemeSpec>>;
  readonly defaultTheme: string;
  readonly pages: readonly PageEntrySpec[];
}
