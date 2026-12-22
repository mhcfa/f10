/**
 * Browser-safe ES2023 TypeScript barrel for `f10` structured video authoring,
 * audit formatting, and sidecar caption export.
 *
 * Zero `node:*`, DOM, network, or FFmpeg dependencies; WASM initializes lazily.
 */

export type {
  ChartPart,
  ChartRole,
  EmphasisFillBlend,
  EmphasisStyle,
  SlideDirection,
  SvgDrawFillMode,
  SvgDrawOrder,
  TableSection,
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
  VoiceSpec,
} from "./spec.js";

export { beat, scene, storyboard, target } from "./builders.js";
export type { BeatInput, SceneInput, SceneTransitionInput, StoryboardInput } from "./builders.js";

export { formatSrt, formatVtt } from "./sidecar.js";

export { formatVideoAuditText } from "./audit.js";
