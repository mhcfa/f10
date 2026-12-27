/**
 * Shared S16/S17 wire types mirroring `f10-core` font and Pass 4 audit JSON contracts.
 */

import type { DiagnosticCode } from "./diagnostics.js";
import type { ChartSpec, TableRowKind } from "./spec.js";

export type FontSlant = "normal" | "italic" | "oblique";

export interface FontAxisInfo {
  readonly tag: string;
  readonly min: number;
  readonly default: number;
  readonly max: number;
}

export interface FontFaceInfo {
  readonly id: number;
  readonly blobId: number;
  readonly faceIndex: number;
  readonly family: string;
  readonly weight: number;
  readonly slant: FontSlant;
  readonly axes?: readonly FontAxisInfo[];
}

export type MarkdownView = "layout";

export type WrapperDisplay = "collapsed" | "expanded";

export type PageSelector = number | string;

export interface MarkdownOptions {
  readonly pages?: readonly PageSelector[];
  readonly wrappers?: WrapperDisplay;
}

export interface DebugPdfOptions {
  readonly pages?: readonly PageSelector[];
  readonly wrappers?: WrapperDisplay;
}

export interface PptxOptions {
  readonly fontMap?: Readonly<Record<string, string>>;
}

export type RasterSize =
  | { readonly type: "scale"; readonly scale: number }
  | { readonly type: "canvas"; readonly width: number; readonly height: number };

export interface RasterOptions {
  readonly size?: RasterSize;
}

export interface RasterFrame {
  readonly width: number;
  readonly height: number;
  readonly data: Uint8Array;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export type ChartPreset = ChartSpec["type"];

export type TargetNodeKind =
  | "box"
  | "stack"
  | "row"
  | "grid"
  | "layer"
  | "diagram"
  | "text"
  | "list"
  | "table"
  | "image"
  | "chart"
  | "rule";

export type ChartMarkKind =
  | "referenceLine"
  | "categoryLine"
  | "band"
  | "pointMarker"
  | "callout"
  | "growthArrow"
  | "lineOverlay";

export type ChartTarget =
  | { readonly kind: "bar"; readonly categoryIndex: number }
  | {
      readonly kind: "groupedBar";
      readonly categoryIndex: number;
      readonly seriesIndex: number;
    }
  | {
      readonly kind: "stackedSegment";
      readonly categoryIndex: number;
      readonly seriesIndex: number;
    }
  | { readonly kind: "stackCategory"; readonly categoryIndex: number }
  | { readonly kind: "bridgeStep"; readonly stepIndex: number }
  | { readonly kind: "series"; readonly seriesIndex: number }
  | { readonly kind: "range"; readonly rangeIndex: number }
  | {
      readonly kind: "xyPoint";
      readonly seriesIndex: number;
      readonly pointIndex: number;
    }
  | { readonly kind: "slice"; readonly sliceIndex: number }
  | { readonly kind: "donutCenter" }
  | {
      readonly kind: "tile";
      readonly groupIndex?: number;
      readonly itemIndex: number;
    }
  | { readonly kind: "treemapGroup"; readonly groupIndex: number }
  | { readonly kind: "sankeyStage"; readonly stageIndex: number }
  | { readonly kind: "sankeyNode"; readonly nodeId: string }
  | {
      readonly kind: "sankeyLink";
      readonly sourceId: string;
      readonly targetId: string;
    }
  | { readonly kind: "mark"; readonly markIndex: number };

export interface ChartMarkTargetInfo {
  readonly markIndex: number;
  readonly kind: ChartMarkKind;
  readonly label?: string;
}

export interface SankeyStageTargetInfo {
  readonly stageIndex: number;
  readonly label?: string;
  readonly nodeIds: readonly string[];
}

export interface ChartTargetEntry {
  readonly target: ChartTarget;
  readonly label?: string;
  readonly hasShape: boolean;
  readonly hasLabel: boolean;
  readonly layoutOrder?: number;
  readonly rect?: Rect;
}

export interface ChartTargets {
  readonly preset: ChartPreset;
  readonly categories: readonly string[];
  readonly series: readonly string[];
  readonly marks: readonly ChartMarkTargetInfo[];
  readonly sankeyStages?: readonly SankeyStageTargetInfo[];
  readonly targets: readonly ChartTargetEntry[];
}

export interface TableCellTargetInfo {
  readonly colStart: number;
  readonly colSpan: number;
  readonly rect: Rect;
}

export interface TableRowTargetInfo {
  readonly index: number;
  readonly firstCellText?: string;
  readonly rect: Rect;
  readonly cells: readonly TableCellTargetInfo[];
}

export interface TableBodyRowTargetInfo {
  readonly index: number;
  readonly kind: TableRowKind;
  readonly firstCellText?: string;
  readonly rect: Rect;
  readonly cells: readonly TableCellTargetInfo[];
}

export interface TableColumnTargetInfo {
  readonly index: number;
  readonly headerText?: string;
  readonly rect: Rect;
}

export interface TableTargets {
  readonly headerRows: readonly TableRowTargetInfo[];
  readonly bodyRows: readonly TableBodyRowTargetInfo[];
  readonly columns: readonly TableColumnTargetInfo[];
}

export interface ListItemTargetInfo {
  readonly index: number;
  readonly depth: number;
  readonly text: string;
  readonly rect: Rect;
}

export interface ListTargets {
  readonly items: readonly ListItemTargetInfo[];
}

export interface DiagramConnectorLabelTargetInfo {
  readonly index: number;
  readonly elementId?: string;
  readonly rect: Rect;
}

export interface DiagramAnchorTargetInfo {
  readonly name: string;
  readonly rect: Rect;
  readonly elementId?: string;
  readonly parentAnchor?: string;
}

export interface DiagramBusBranchTargetInfo {
  readonly index: number;
  readonly toAnchor: string;
  readonly labels: readonly DiagramConnectorLabelTargetInfo[];
}

export type DiagramConnectorTargetInfo =
  | {
      readonly kind: "edge";
      readonly index: number;
      readonly fromAnchor: string;
      readonly toAnchor: string;
      readonly labels: readonly DiagramConnectorLabelTargetInfo[];
    }
  | {
      readonly kind: "bus";
      readonly index: number;
      readonly fromAnchor: string;
      readonly labels: readonly DiagramConnectorLabelTargetInfo[];
      readonly branches: readonly DiagramBusBranchTargetInfo[];
    };

export interface DiagramTargets {
  readonly anchors: readonly DiagramAnchorTargetInfo[];
  readonly connectors: readonly DiagramConnectorTargetInfo[];
}

export type TargetImageFormat = "png" | "jpeg" | "webp" | "svg";

export type SvgElementKind = "group" | "path" | "text" | "image";

export interface SvgElementTargetInfo {
  readonly id: string;
  readonly kind: SvgElementKind;
  readonly rect: Rect;
  readonly parentId?: string;
}

export interface ImageTargets {
  readonly format: TargetImageFormat;
  readonly svgElements?: readonly SvgElementTargetInfo[];
  readonly duplicateSvgIds?: readonly string[];
}

export type TargetNodeDetail =
  | ({ readonly type: "chart" } & ChartTargets)
  | ({ readonly type: "table" } & TableTargets)
  | ({ readonly type: "list" } & ListTargets)
  | ({ readonly type: "diagram" } & DiagramTargets)
  | ({ readonly type: "image" } & ImageTargets);

export interface NodeTargetInfo {
  readonly id: string;
  readonly kind: TargetNodeKind;
  readonly astPath: string;
  readonly label?: string;
  readonly rect: Rect;
  readonly detail?: TargetNodeDetail;
}

export interface SpanTargetInfo {
  readonly id: string;
  readonly astPath: string;
  readonly ownerNodeId?: string;
  readonly text: string;
  readonly rects: readonly Rect[];
}

export interface PageTargets {
  readonly page: number;
  readonly pageId?: string;
  readonly size: Size;
  readonly nodes: readonly NodeTargetInfo[];
  readonly spans: readonly SpanTargetInfo[];
}

export interface DocumentTargets {
  readonly pages: readonly PageTargets[];
}

export interface PageSummary {
  readonly page: number;
  readonly pageId?: string;
  readonly pageNumber: string;
  readonly bookmark?: string;
  readonly theme: string;
  readonly size: Size;
  readonly nodeCount: number;
  readonly errorCount: number;
  readonly warningCount: number;
}

export interface DocumentSummary {
  readonly title?: string;
  readonly pageCount: number;
  readonly nodeCount: number;
  readonly errorCount: number;
  readonly warningCount: number;
  readonly canEmitPdf: boolean;
  readonly diagnosticsByCode: Readonly<Partial<Record<DiagnosticCode, number>>>;
  readonly pages: readonly PageSummary[];
}
