/**
 * Browser-safe ES2023 TypeScript barrel for `f10` structured video authoring,
 * audit formatting, and sidecar caption export.
 *
 * Zero `node:*`, DOM, network, or FFmpeg dependencies; WASM initializes lazily.
 */

export { VIDEO_AUDIT_DIAGNOSTIC_CODES, VIDEO_PRESETS, isVideoAuditDiagnosticCode } from "./spec.js";
export type {
  ActionSpec,
  AttentionUntil,
  BeatSpec,
  CaptionCue,
  ChartMarkSelector,
  ChartPart,
  ChartRole,
  ChartTargetSelector,
  DiagramConnectorSelector,
  DiagramLabelSelector,
  EmphasisFillBlend,
  EmphasisStyle,
  IndexOrName,
  RevealChartOrder,
  RevealDirection,
  SankeyNodeSelector,
  SceneSpec,
  SceneTransitionSpec,
  SidecarFormatOptions,
  SlideDirection,
  StoryboardDefaultsSpec,
  StoryboardMusicSpec,
  StoryboardSpec,
  SvgDrawFillMode,
  SvgDrawOrder,
  TableSection,
  TargetSelector,
  VideoAuditBeatEntry,
  VideoAuditDiagnostic,
  VideoAuditDiagnosticCode,
  VideoAuditReport,
  VideoAuditSceneEntry,
  VideoAuditThresholds,
  VideoConfig,
} from "./spec.js";

export { beat, scene, storyboard, target } from "./builders.js";
export type { BeatInput, SceneInput, SceneTransitionInput, StoryboardInput } from "./builders.js";

export { formatSrt, formatVtt } from "./sidecar.js";

export { formatVideoAuditText } from "./audit-format.js";
