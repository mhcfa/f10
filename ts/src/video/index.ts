/**
 * Browser-safe ES2023 TypeScript barrel for `f10` structured video authoring,
 * caption verification, audit formatting, and sidecar caption export.
 *
 * Zero `node:*`, DOM, network, or FFmpeg dependencies; WASM initializes lazily.
 */

export { TEXT_FILL_DIAGNOSTIC_CODES, checkTextFills, isTextFillDiagnosticCode } from "./runtime.js";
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
} from "./runtime.js";

export { VIDEO_AUDIT_DIAGNOSTIC_CODES, VIDEO_PRESETS, isVideoAuditDiagnosticCode } from "./spec.js";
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
} from "./spec.js";

export { beat, scene, storyboard, target } from "./builders.js";
export type { BeatInput, SceneInput, SceneTransitionInput, StoryboardInput } from "./builders.js";

export { formatSrt, formatVtt } from "./sidecar.js";

export { formatVideoAuditText } from "./audit.js";
