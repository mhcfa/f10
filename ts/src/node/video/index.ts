/**
 * Node conditional entrypoint for `"f10-engine/video"`.
 *
 * Explicitly re-exports every public browser-safe runtime symbol (10 values) and type (38 types)
 * from `../../video/index.js` with exact `Object.is` parity, plus Node `checkVideo()`,
 * `renderVideo()`, and `VideoError` contracts (6 values + 12 types) — without
 * eagerly initializing WASM on import.
 */

// ---------------------------------------------------------------------------
// Explicit re-exports of browser-safe video SDK (10 values + 38 types)
// ---------------------------------------------------------------------------

export type {
  ChartPart,
  ChartRole,
  EmphasisFillBlend,
  EmphasisStyle,
  SlideDirection,
  SvgDrawFillMode,
  SvgDrawOrder,
  TableSection,
} from "../../video/index.js";

export {
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  VIDEO_PRESETS,
  isVideoAuditDiagnosticCode,
} from "../../video/index.js";
export type {
  ActionSpec,
  AttentionUntil,
  BeatSpec,
  CaptionCue,
  ChartMarkSelector,
  ChartTargetSelector,
  DiagramConnectorSelector,
  DiagramLabelSelector,
  IndexOrName,
  RevealChartOrder,
  RevealDirection,
  SankeyNodeSelector,
  SceneSpec,
  SceneTransitionSpec,
  SidecarFormatOptions,
  StoryboardDefaultsSpec,
  StoryboardMusicSpec,
  StoryboardSpec,
  TargetSelector,
  VideoAuditBeatEntry,
  VideoAuditDiagnostic,
  VideoAuditDiagnosticCode,
  VideoAuditReport,
  VideoAuditSceneEntry,
  VideoAuditThresholds,
  VideoConfig,
} from "../../video/index.js";

export { beat, scene, storyboard, target } from "../../video/index.js";
export type {
  BeatInput,
  SceneInput,
  SceneTransitionInput,
  StoryboardInput,
} from "../../video/index.js";

export { formatSrt, formatVtt } from "../../video/index.js";

export { formatVideoAuditText } from "../../video/index.js";

// ---------------------------------------------------------------------------
// Node video exports (6 values + 12 types)
// ---------------------------------------------------------------------------

export { VIDEO_ERROR_CODES, VideoError, isVideoError, isVideoErrorCode } from "./errors.js";
export type { VideoErrorCode, VideoErrorOptions } from "./errors.js";

export type {
  AbortSignalLike,
  LoadedBeatAudio,
  LoudnessStats,
  ResolvedStoryboardAudio,
  VideoCheckResult,
  VideoQuality,
} from "./types.js";

export { checkVideo } from "./check.js";
export type { CheckVideoOptions } from "./check.js";

export { renderVideo } from "./render.js";
export type { RenderVideoOptions, RenderVideoResult, VideoRenderProgressEvent } from "./render.js";
