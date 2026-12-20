/**
 * Browser-safe pure ES2023 TypeScript barrel for `f10` structured video authoring,
 * target resolution, CFR timeline solving, sidecar captions, and temporal auditing.
 *
 * Zero host runtime, DOM, network, FFmpeg, or WASM imports.
 */

export { VIDEO_AUDIT_DIAGNOSTIC_CODES, VIDEO_PRESETS, isVideoAuditDiagnosticCode } from "./spec.js";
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
} from "./spec.js";

export {
  beatKey,
  estimateSpeechDurationSec,
  expandPronunciations,
  resolveBeatSpeech,
  resolveStoryboardSpeech,
} from "./pronunciation.js";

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
} from "./builders.js";
export type {
  BeatInput,
  ChartMarkSelectorInput,
  DiagramConnectorSelectorInput,
  DiagramLabelSelectorInput,
  SankeyNodeSelectorInput,
  SceneInput,
  SceneTransitionInput,
  StoryboardInput,
} from "./builders.js";

export { resolveDefaultCaptionMode, solveVideoTimeline } from "./timeline.js";

export { extractCaptionCues, formatSrt, formatVtt } from "./sidecar.js";

export {
  auditVideoTimeline,
  buildCaptionCheckRequest,
  formatVideoAuditJson,
  formatVideoAuditText,
} from "./audit.js";
