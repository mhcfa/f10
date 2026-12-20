/**
 * Node conditional entrypoint for `"f10-engine/video"`.
 *
 * Explicitly re-exports every public browser-safe runtime symbol (45 values) and type (46 types)
 * from `../../video/index.js` with exact `Object.is` parity, plus Node TTS adapters, content-hash
 * audio cache, WAV DSP, FFmpeg `-16 LUFS` mastering, `checkVideo()`, and worker-pool MP4
 * `renderVideo()` — without eagerly initializing WASM on import.
 */

// ---------------------------------------------------------------------------
// Explicit re-exports of browser-safe pure video SDK (45 values + 46 types)
// ---------------------------------------------------------------------------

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

export { resolveDefaultCaptionMode, solveVideoTimeline } from "../../video/index.js";

export { extractCaptionCues, formatSrt, formatVtt } from "../../video/index.js";

export {
  auditVideoTimeline,
  buildCaptionCheckRequest,
  formatVideoAuditJson,
  formatVideoAuditText,
} from "../../video/index.js";

// ---------------------------------------------------------------------------
// Node video exports (errors, WAV DSP, TTS, content-hash cache, mastering, check)
// ---------------------------------------------------------------------------

export { VIDEO_ERROR_CODES, VideoError, isVideoError, isVideoErrorCode } from "./errors.js";
export type { VideoErrorCode, VideoErrorOptions } from "./errors.js";

export {
  DEFAULT_TRIM_OPTIONS,
  createSilenceWavPcm16,
  encodeWavPcm16,
  parseWav,
  parseWavHeader,
  trimAndLevelWav,
  wrapPcm16AsWav,
} from "./wav.js";
export type {
  ParseWavOptions,
  TrimAndLevelOptions,
  TrimAndLevelResult,
  WavAudio,
  WavHeaderInfo,
} from "./wav.js";

export {
  DEFAULT_ELEVENLABS_TTS_MODEL,
  DEFAULT_OPENAI_BASE_URL,
  DEFAULT_OPENAI_TTS_MODEL,
  DEFAULT_TTS_MAX_RETRIES,
  DEFAULT_TTS_RETRY_BASE_DELAY_MS,
  DEFAULT_TTS_TIMEOUT_MS,
  createDefaultTtsSynthesizer,
  synthesizeBeat,
} from "./tts.js";
export type {
  FetchLike,
  TtsSynthesizeOptions,
  TtsSynthesizeRequest,
  TtsSynthesizeResult,
  TtsSynthesizer,
} from "./tts.js";

export {
  DEFAULT_TTS_CACHE_SUBDIR,
  DEFAULT_TTS_CONCURRENCY,
  TTS_CACHE_SCHEMA_VERSION,
  computeTtsCacheKey,
  resolveStoryboardAudio,
} from "./cache.js";
export type {
  CachedBeatAudio,
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  TtsCacheKeyInput,
  TtsCacheMetadata,
  TtsProgressEvent,
} from "./cache.js";

export {
  DEFAULT_LOUDNESS_TARGET_LUFS,
  DEFAULT_LRA_LU,
  DEFAULT_MASTER_SAMPLE_RATE,
  DEFAULT_TRUE_PEAK_DBTP,
  assembleTimelineWav,
  masterNarrationAudio,
} from "./audio.js";
export type {
  BeatClipInput,
  LoudnessStats,
  MasterAudioOptions,
  MasteredAudioResult,
} from "./audio.js";

export { checkVideo } from "./check.js";
export type { CheckVideoOptions, VideoCheckResult } from "./check.js";

export { DEFAULT_MAX_IN_FLIGHT, DEFAULT_RASTER_WORKERS, deriveDraftVideoConfig } from "./config.js";

export { BT709_VIDEO_FILTER } from "./mux.js";
export type { VideoQuality } from "./mux.js";

export { renderVideo } from "./render.js";
export type { RenderVideoOptions, RenderVideoResult, VideoRenderProgressEvent } from "./render.js";
