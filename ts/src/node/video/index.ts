/**
 * Node conditional entrypoint for `"f10-engine/video"`.
 *
 * Explicitly re-exports every public browser-safe runtime symbol (13 values) and type (43 types)
 * from `../../video/index.js` with exact `Object.is` parity, plus Node `checkVideo()`,
 * `renderVideo()`, and `VideoError` contracts (6 values + 17 types) — without eagerly
 * initializing WASM on import.
 */

// ---------------------------------------------------------------------------
// Explicit re-exports of browser-safe video SDK (13 values + 43 types)
// ---------------------------------------------------------------------------

export {
  TEXT_FILL_DIAGNOSTIC_CODES,
  checkTextFills,
  isTextFillDiagnosticCode,
} from "../../video/index.js";
export type {
  ChartPart,
  ChartRole,
  SlideDirection,
  TextFillCheckEntry,
  TextFillCheckEntryResult,
  TextFillCheckReport,
  TextFillCheckRequest,
  TextFillDiagnostic,
  TextFillDiagnosticCode,
  TextFillFit,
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
  SceneCaptionsSpec,
  SceneSpec,
  SceneTransitionSpec,
  SidecarFormatOptions,
  StoryboardCaptionMode,
  StoryboardCaptionsSpec,
  StoryboardDefaultsSpec,
  StoryboardSpec,
  TargetSelector,
  VideoAuditBeatEntry,
  VideoAuditDiagnostic,
  VideoAuditDiagnosticCode,
  VideoAuditReport,
  VideoAuditSceneEntry,
  VideoAuditThresholds,
  VideoConfig,
  VoiceSpec,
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
// Node video exports (6 values + 17 types)
// ---------------------------------------------------------------------------

export { VIDEO_ERROR_CODES, VideoError, isVideoError, isVideoErrorCode } from "./errors.js";
export type { VideoErrorCode, VideoErrorOptions } from "./errors.js";

export type {
  FetchLike,
  TtsSynthesizeOptions,
  TtsSynthesizeRequest,
  TtsSynthesizeResult,
  TtsSynthesizer,
} from "./tts.js";

export type { CachedBeatAudio, ResolvedStoryboardAudio, TtsProgressEvent } from "./cache.js";

export type { LoudnessStats } from "./audio.js";

export { checkVideo } from "./check.js";
export type { CheckVideoOptions, VideoCheckResult } from "./check.js";

export type { VideoQuality } from "./mux.js";

export { renderVideo } from "./render.js";
export type { RenderVideoOptions, RenderVideoResult, VideoRenderProgressEvent } from "./render.js";
