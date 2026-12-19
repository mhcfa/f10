/**
 * Shared S16/S17 wire types mirroring `f10-core` font and Pass 4 audit JSON contracts.
 */

import type { DiagnosticCode, Severity } from "./diagnostics.js";
import type { ChartSpec, StrokeStyle, TableRowKind, TextAlign } from "./spec.js";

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

export interface PixelSize {
  readonly width: number;
  readonly height: number;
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
}

export interface ChartTargets {
  readonly preset: ChartPreset;
  readonly categories: readonly string[];
  readonly series: readonly string[];
  readonly marks: readonly ChartMarkTargetInfo[];
  readonly sankeyStages?: readonly SankeyStageTargetInfo[];
  readonly targets: readonly ChartTargetEntry[];
}

export interface TableRowTargetInfo {
  readonly index: number;
  readonly firstCellText?: string;
}

export interface TableBodyRowTargetInfo {
  readonly index: number;
  readonly kind: TableRowKind;
  readonly firstCellText?: string;
}

export interface TableColumnTargetInfo {
  readonly index: number;
  readonly headerText?: string;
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
}

export interface ListTargets {
  readonly items: readonly ListItemTargetInfo[];
}

export interface DiagramConnectorLabelTargetInfo {
  readonly index: number;
  readonly elementId?: string;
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
  readonly connectors: readonly DiagramConnectorTargetInfo[];
}

export type TargetNodeDetail =
  | ({ readonly type: "chart" } & ChartTargets)
  | ({ readonly type: "table" } & TableTargets)
  | ({ readonly type: "list" } & ListTargets)
  | ({ readonly type: "diagram" } & DiagramTargets);

export interface NodeTargetInfo {
  readonly id: string;
  readonly kind: TargetNodeKind;
  readonly astPath: string;
  readonly label?: string;
  readonly rect: Rect;
  readonly detail?: TargetNodeDetail;
}

export interface PageTargets {
  readonly page: number;
  readonly pageId?: string;
  readonly size: Size;
  readonly nodes: readonly NodeTargetInfo[];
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

export type ChartRole = "chrome" | "data" | "mark";

export type ChartPart =
  | "shape"
  | "stroke"
  | "connector"
  | "marker"
  | "arrowhead"
  | "leader"
  | "label"
  | "backdrop";

export type FrameTarget =
  | { readonly type: "node"; readonly id: string }
  | { readonly type: "chartRole"; readonly id: string; readonly role: ChartRole }
  | {
      readonly type: "chart";
      readonly id: string;
      readonly target: ChartTarget;
      readonly part?: ChartPart;
    }
  | { readonly type: "tableHeaderRow"; readonly id: string; readonly index: number }
  | { readonly type: "tableBodyRow"; readonly id: string; readonly index: number }
  | { readonly type: "tableColumn"; readonly id: string; readonly index: number }
  | { readonly type: "listItem"; readonly id: string; readonly index: number }
  | { readonly type: "diagramConnector"; readonly id: string; readonly index: number }
  | {
      readonly type: "diagramBusBranch";
      readonly id: string;
      readonly connectorIndex: number;
      readonly branchIndex: number;
    }
  | {
      readonly type: "diagramConnectorLabel";
      readonly id: string;
      readonly connectorIndex: number;
      readonly branchIndex?: number;
      readonly labelIndex: number;
    };

export type TransformAnchor =
  | { readonly type: "center" }
  | { readonly type: "baseline" }
  | { readonly type: "topLeft" }
  | { readonly type: "point"; readonly x: number; readonly y: number };

export interface Transform2D {
  readonly translateX?: number;
  readonly translateY?: number;
  readonly scaleX?: number;
  readonly scaleY?: number;
  readonly rotateDeg?: number;
  readonly anchor?: TransformAnchor;
}

export type WipeDirection = "leftToRight" | "rightToLeft" | "topToBottom" | "bottomToTop";

export type ClipOverride =
  | {
      readonly type: "rect";
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    }
  | {
      readonly type: "wipe";
      readonly direction: WipeDirection;
      readonly progress: number;
    };

export type StrokeRevealMode = "sequential" | "perSubpath";

export type ArrowheadReveal = "lateFade" | "trackTip" | "hidden";

export type MarkerReveal = "atEnd" | "alongStroke" | "explicit";

export interface StrokeReveal {
  readonly progress: number;
  readonly mode?: StrokeRevealMode;
  readonly arrowhead?: ArrowheadReveal;
  readonly markers?: MarkerReveal;
}

export type TextRevealUnit = "char" | "word" | "line";

export type TextRevealCutoff =
  | { readonly type: "progress"; readonly progress: number; readonly unit?: TextRevealUnit }
  | { readonly type: "byteOffset"; readonly bytes: number };

export interface TextCursor {
  readonly width?: number;
  readonly color?: string;
  readonly opacity?: number;
}

export interface TextReveal {
  readonly cutoff: TextRevealCutoff;
  readonly cursor?: TextCursor;
}

export interface ImageTransform {
  readonly scale?: number;
  readonly panX?: number;
  readonly panY?: number;
}

export interface TargetOverride {
  readonly target: FrameTarget;
  readonly opacity?: number;
  readonly transform?: Transform2D;
  readonly clip?: ClipOverride;
  readonly strokeReveal?: StrokeReveal;
  readonly textReveal?: TextReveal;
  readonly imageTransform?: ImageTransform;
}

export type EmphasisBoxRegion =
  | { readonly type: "target"; readonly target: FrameTarget }
  | {
      readonly type: "rect";
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    };

export interface EmphasisBox {
  readonly region: EmphasisBoxRegion;
  readonly strokeColor: string;
  readonly strokeWidth?: number;
  readonly strokeStyle?: StrokeStyle;
  readonly fillColor?: string;
  readonly padding?: number;
  readonly radius?: number;
  readonly opacity?: number;
  readonly scale?: number;
}

export type CaptionMode = "none" | "outerBar" | "safeZone";

export interface SafeZoneRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface CaptionStyle {
  readonly fontFamilies?: readonly string[];
  readonly fontSize?: number;
  readonly fontWeight?: number;
  readonly italic?: boolean;
  readonly leading?: number;
  readonly textColor?: string;
  readonly backgroundColor?: string;
  readonly borderColor?: string;
  readonly align?: TextAlign;
  readonly barHeightRatio?: number;
  readonly safeZone?: SafeZoneRect;
}

export interface CaptionOverlay {
  readonly mode?: CaptionMode;
  readonly text?: string;
  readonly style?: CaptionStyle;
}

export interface FrameState {
  readonly overrides?: readonly TargetOverride[];
  readonly emphasisBoxes?: readonly EmphasisBox[];
  readonly caption?: CaptionOverlay;
}

export type SlideDirection = "left" | "right" | "up" | "down";

export type TransitionKind =
  | { readonly type: "fade" }
  | { readonly type: "slide"; readonly direction: SlideDirection };

export interface TransitionSpec {
  readonly kind: TransitionKind;
  readonly progress: number;
  readonly fromState?: FrameState;
  readonly toState?: FrameState;
  readonly caption?: CaptionOverlay;
}

export const CAPTION_DIAGNOSTIC_CODES = [
  "MISSING_GLYPH",
  "CAPTION_LINE_LIMIT_EXCEEDED",
  "CAPTION_OVERFLOW",
] as const;

export type CaptionDiagnosticCode = (typeof CAPTION_DIAGNOSTIC_CODES)[number];

const CAPTION_DIAGNOSTIC_CODE_SET: ReadonlySet<string> = new Set(CAPTION_DIAGNOSTIC_CODES);

export function isCaptionDiagnosticCode(value: unknown): value is CaptionDiagnosticCode {
  return typeof value === "string" && CAPTION_DIAGNOSTIC_CODE_SET.has(value);
}

export interface CaptionCheckEntry {
  readonly id?: string;
  readonly text: string;
  readonly mode?: CaptionMode;
  readonly style?: CaptionStyle;
}

export interface CaptionCheckRequest {
  readonly canvasWidth: number;
  readonly canvasHeight: number;
  readonly mode: CaptionMode;
  readonly style?: CaptionStyle;
  readonly maxLines?: number;
  readonly entries: readonly CaptionCheckEntry[];
}

export interface CaptionDiagnostic {
  readonly code: CaptionDiagnosticCode;
  readonly severity: Severity;
  readonly entryIndex: number;
  readonly entryId?: string;
  readonly lineCount: number;
  readonly message: string;
}

export interface CaptionCheckEntryResult {
  readonly entryIndex: number;
  readonly entryId?: string;
  readonly lineCount: number;
  readonly overflowsBox: boolean;
  readonly missingGlyphCount: number;
}

export interface CaptionCheckReport {
  readonly hasErrors: boolean;
  readonly errorCount: number;
  readonly warningCount: number;
  readonly entries: readonly CaptionCheckEntryResult[];
  readonly diagnostics: readonly CaptionDiagnostic[];
}
