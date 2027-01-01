/**
 * Checked-in browser-safe TypeScript contract for `crates/f10-wasm` (`#f10-wasm`).
 *
 * Keeps `tsconfig.build.json` (`"types": []`, no DOM globals) and clean checkouts before
 * `pnpm run build:wasm` free of `any` and DOM-only types.
 */

export interface WasmContractResponseLike {
  readonly ok: boolean;
  readonly status: number;
  readonly statusText: string;
  readonly url: string;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface WasmContractUrlLike {
  readonly href: string;
  toString(): string;
}

export type WasmContractSyncInitInput = ArrayBuffer | ArrayBufferView;

export type WasmContractInitInput =
  | string
  | WasmContractUrlLike
  | WasmContractResponseLike
  | WasmContractSyncInitInput;

export class CompiledDocument implements Disposable {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  diagnostics(): string;
  emitDebugPdf(optionsJson?: string | null): Uint8Array;
  emitPdf(): Uint8Array;
  emitPptx(optionsJson?: string | null): Uint8Array;
  rasterSession(optionsJson?: string | null): RasterSession;
  summary(): string;
  targets(): string;
  toMarkdown(view: string, optionsJson?: string | null): string;
}

export class RasterSession implements Disposable {
  private constructor();
  free(): void;
  [Symbol.dispose](): void;
  lastFrameHeight(): number;
  lastFrameWidth(): number;
  pagePixelSize(pageJson: string): string;
  renderFrame(pageJson: string, stateJson?: string | null): Uint8Array;
  renderPng(pageJson: string, stateJson?: string | null): Uint8Array;
  renderTransition(fromPageJson: string, toPageJson: string, transitionJson: string): Uint8Array;
  renderTransitionPng(fromPageJson: string, toPageJson: string, transitionJson: string): Uint8Array;
}

export class FontSet implements Disposable {
  constructor();
  free(): void;
  [Symbol.dispose](): void;
  blobBytes(index: number): Uint8Array | undefined;
  blobCount(): number;
  faceCount(): number;
  faces(): string;
  familyNames(): string[];
  hasFamily(name: string): boolean;
  register(bytes: Uint8Array): string;
  static readonly withBundledLatin?: () => FontSet;
}

export class ImageAssets implements Disposable {
  constructor();
  free(): void;
  [Symbol.dispose](): void;
  containsKey(key: string): boolean;
  get(key: string): Uint8Array | undefined;
  insert(key: string, bytes: Uint8Array): void;
  isEmpty(): boolean;
  keys(): string[];
  len(): number;
}

export function compile(specJson: string, fonts: FontSet, images: ImageAssets): CompiledDocument;

export function formatNumber(value: number, format?: string | null): string;

export function formatSignedDelta(value: number, format?: string | null): string;

export function hasBundledFonts(): boolean;

export function hasPptxSupport(): boolean;

export function hasRasterSupport(): boolean;

export function hasSvgSupport(): boolean;

export function initSync(module: { readonly module: WasmContractSyncInitInput }): unknown;

export default function init(module_or_path?: {
  readonly module_or_path: WasmContractInitInput;
}): Promise<unknown>;
