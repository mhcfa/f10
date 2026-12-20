/**
 * Node conditional entrypoint for `"f10-engine/video"`.
 *
 * Explicitly re-exports every public browser-safe runtime symbol (49 values) and type (78 types)
 * from `../../video/index.js` with exact `Object.is` parity, plus Node TTS adapters, content-hash
 * audio cache, FFmpeg `-16 LUFS` mastering, `checkVideo()`, and worker-pool MP4 `renderVideo()`
 * — without eagerly initializing WASM on import.
 */

// ---------------------------------------------------------------------------
// Explicit re-exports of browser-safe video SDK (49 values + 78 types)
// ---------------------------------------------------------------------------

export {
  RasterSession,
  TEXT_FILL_DIAGNOSTIC_CODES,
  checkTextFills,
  isTextFillDiagnosticCode,
  openRasterSession,
} from "../../video/index.js";
export type {
  ArrowheadReveal,
  ChartPart,
  ChartRole,
  ClipOverride,
  EmphasisBox,
  EmphasisBoxRegion,
  FrameState,
  FrameTarget,
  ImageTransform,
  MarkerReveal,
  PixelSize,
  SlideDirection,
  StrokeReveal,
  StrokeRevealMode,
  TargetOverride,
  TextCursor,
  TextFill,
  TextFillCheckEntry,
  TextFillCheckEntryResult,
  TextFillCheckReport,
  TextFillCheckRequest,
  TextFillDiagnostic,
  TextFillDiagnosticCode,
  TextFillFit,
  TextReveal,
  TextRevealCutoff,
  TextRevealUnit,
  Transform2D,
  TransformAnchor,
  TransitionKind,
  TransitionSpec,
  WipeDirection,
} from "../../video/index.js";

export {
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  VIDEO_PRESETS,
  isVideoAuditDiagnosticCode,
} from "../../video/index.js";
export type {
  ActionSpec,
  AttentionUntil,
  AuditVideoTimelineInput,
  BeatDurationInput,
  BeatSpec,
  CaptionCue,
  ChartMarkSelector,
  ChartTargetSelector,
  DiagramConnectorSelector,
  DiagramLabelSelector,
  FrameRun,
  GrowBarsOrder,
  IndexOrName,
  RenderUnit,
  ResolvedBeatSpeech,
  RevealDirection,
  SankeyNodeSelector,
  SceneCaptionsSpec,
  SceneSpec,
  SceneTransitionSpec,
  SidecarFormatOptions,
  SolveVideoTimelineInput,
  SolvedBeat,
  SolvedScene,
  SolvedVideoTimeline,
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

export {
  beatKey,
  estimateSpeechDurationSec,
  expandPronunciations,
  resolveBeatSpeech,
  resolveStoryboardSpeech,
} from "../../video/index.js";

export {
  barTarget,
  beat,
  bridgeStepTarget,
  chartRoleTarget,
  diagramBusBranchTarget,
  diagramConnectorLabelTarget,
  diagramConnectorTarget,
  donutCenterTarget,
  groupedBarTarget,
  listItemTarget,
  markTarget,
  nodeTarget,
  rangeTarget,
  sankeyLinkTarget,
  sankeyNodeTarget,
  sankeyStageTarget,
  scene,
  seriesTarget,
  sliceTarget,
  stackCategoryTarget,
  stackedSegmentTarget,
  storyboard,
  tableBodyRowTarget,
  tableColumnTarget,
  tableHeaderRowTarget,
  tileTarget,
  treemapGroupTarget,
  xyPointTarget,
} from "../../video/index.js";
export type {
  BeatInput,
  ChartMarkSelectorInput,
  DiagramConnectorSelectorInput,
  DiagramLabelSelectorInput,
  SankeyNodeSelectorInput,
  SceneInput,
  SceneTransitionInput,
  StoryboardInput,
} from "../../video/index.js";

export { solveVideoTimeline } from "../../video/index.js";

export { extractCaptionCues, formatSrt, formatVtt } from "../../video/index.js";

export {
  auditVideoTimeline,
  buildCaptionCheckRequest,
  formatVideoAuditJson,
  formatVideoAuditText,
} from "../../video/index.js";

// ---------------------------------------------------------------------------
// Node video exports (errors, TTS, content-hash cache, mastering, check, render)
// ---------------------------------------------------------------------------

export { VIDEO_ERROR_CODES, VideoError, isVideoError, isVideoErrorCode } from "./errors.js";
export type { VideoErrorCode, VideoErrorOptions } from "./errors.js";

export type { TrimAndLevelOptions } from "./wav.js";

export { createDefaultTtsSynthesizer, synthesizeBeat } from "./tts.js";
export type {
  FetchLike,
  TtsSynthesizeOptions,
  TtsSynthesizeRequest,
  TtsSynthesizeResult,
  TtsSynthesizer,
} from "./tts.js";

export { resolveStoryboardAudio } from "./cache.js";
export type {
  CachedBeatAudio,
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  TtsProgressEvent,
} from "./cache.js";

export { masterNarrationAudio } from "./audio.js";
export type {
  BeatClipInput,
  LoudnessStats,
  MasterAudioOptions,
  MasteredAudioResult,
} from "./audio.js";

export { checkVideo } from "./check.js";
export type { CheckVideoOptions, VideoCheckResult } from "./check.js";

export { deriveDraftVideoConfig } from "./config.js";

export type { VideoQuality } from "./mux.js";

export { renderVideo } from "./render.js";
export type { RenderVideoOptions, RenderVideoResult, VideoRenderProgressEvent } from "./render.js";
