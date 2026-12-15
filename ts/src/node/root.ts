// Node conditional entrypoint for "f10-engine": registers lazy WASM auto-init and mirrors all runtime
// value exports from ../index.js (all "." export conditions point "types" to ./dist/index.d.ts).
import { registerAutoInit } from "../runtime.js";
import { initNode } from "./wasm.js";

registerAutoInit(initNode);

export {
  barSeries,
  bridgeDelta,
  bridgeTotal,
  bubble,
  bubbleSeries,
  callout,
  categoryBand,
  chart,
  exhibit,
  footballField,
  footballFieldRange,
  groupedBars,
  groupedHorizontalBars,
  growthArrow,
  horizontalBars,
  lineOverlay,
  lineSeries,
  multiScenarioLines,
  pointMarker,
  referenceLine,
  scatter,
  scatterSeries,
  stackedHorizontalBars,
  stackedTimelineBars,
  timelineBars,
  valueBand,
  varianceBridge,
  xBand,
  xReferenceLine,
  xyCallout,
  xyPointMarker,
  yBand,
  yReferenceLine,
} from "../index.js";

export {
  autoSlot,
  autoTrack,
  box,
  dashedBorder,
  dashMarker,
  discMarker,
  document,
  dottedBorder,
  doubleBorder,
  edges,
  emph,
  flex,
  fr,
  grid,
  gridItem,
  hRule,
  hSpacer,
  image,
  layer,
  layerItem,
  linearGradient,
  link,
  list,
  listItem,
  noFill,
  numberMarker,
  PAGE_SIZES,
  page,
  pageNumber,
  pageRef,
  pageSize,
  pt,
  row,
  rule,
  solidBorder,
  solidFill,
  spacer,
  span,
  spring,
  squareMarker,
  stack,
  strong,
  sup,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  textRun,
  totalPages,
  vRule,
  vSpacer,
} from "../index.js";

export { assetBytes, assetFile, builtDocument, isBuiltDocument } from "../index.js";

export { DIAGNOSTIC_CODES, isDiagnosticCode } from "../index.js";

export {
  CORE_ERROR_CODES,
  ERROR_CODES,
  F10Error,
  RUNTIME_ERROR_CODES,
  isCoreErrorCode,
  isErrorCode,
  isF10Error,
  isRuntimeErrorCode,
} from "../index.js";

export {
  CompiledDocument,
  FontSet,
  ImageAssets,
  compile,
  formatNumber,
  formatSignedDelta,
  hasBundledFonts,
  hasPptxSupport,
  hasSvgSupport,
  init,
  initSync,
  isInitialized,
} from "../index.js";

export { appendFallbackFonts, extendTheme, theme } from "../index.js";

export {
  assertFiniteDocumentSpec,
  formatMapKey,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  serializeDocumentSpec,
} from "../index.js";
