/**
 * Shared S16/S17 wire types mirroring `f10-core` font and Pass 4 audit JSON contracts.
 */

import type { DiagnosticCode } from "./diagnostics.js";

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

export interface Size {
  readonly width: number;
  readonly height: number;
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
