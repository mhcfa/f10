/**
 * Canonical storyboard DSL, target-selector, motion action, video config, timeline,
 * sidecar, and audit DTO contracts for `f10` structured video authoring.
 *
 * Pure ES2023 browser-safe TypeScript with zero host runtime, I/O, or WASM coupling.
 */

import type { ChartMarkKind, ChartPreset, DocumentTargets, Rect } from "../audit.js";
import type { Severity } from "../diagnostics.js";
import type {
  ChartPart,
  ChartRole,
  EmphasisFillBlend,
  EmphasisStyle,
  FrameState,
  SlideDirection,
  SvgDrawFillMode,
  SvgDrawOrder,
  TableSection,
  TransitionSpec,
} from "./runtime.js";

// ---------------------------------------------------------------------------
// Default constants (single source of truth across builders, resolver, solver, audit)
// ---------------------------------------------------------------------------

export const DEFAULT_VIDEO_MIN_EDGE_PX = 2;
export const DEFAULT_VIDEO_MAX_EDGE_PX = 16_384;
export const DEFAULT_VIDEO_MAX_CANVAS_BYTES = 256 * 1024 * 1024;
export const DEFAULT_VIDEO_MIN_FPS = 1;
export const DEFAULT_VIDEO_MAX_FPS = 120;

export const DEFAULT_VOICE_SPEED = 1.0;
export const MIN_VOICE_SPEED = 0.25;
export const MAX_VOICE_SPEED = 4.0;
export const DEFAULT_GEMINI_TTS_MODEL = "gemini-3.8-flash-tts";

export const DEFAULT_MUSIC_VOLUME_DB = -6;
export const MIN_MUSIC_VOLUME_DB = -60;
export const MAX_MUSIC_VOLUME_DB = 12;
export const DEFAULT_MUSIC_DUCK_DB = -8;
export const MIN_MUSIC_DUCK_DB = -48;
export const MAX_MUSIC_DUCK_DB = 0;
export const DEFAULT_MUSIC_FADE_IN_SEC = 0.5;
export const DEFAULT_MUSIC_FADE_OUT_SEC = 1.5;
export const DEFAULT_MUSIC_LOOP = true;
export const DEFAULT_MUSIC_START_OFFSET_SEC = 0;
export const DEFAULT_MUSIC_DUCK_ATTACK_SEC = 0.25;
export const DEFAULT_MUSIC_DUCK_RELEASE_SEC = 0.6;
export const DEFAULT_MUSIC_DUCK_HOLD_SEC = 1.0;

export const DEFAULT_BEAT_PAUSE_SEC = 0.35;
export const DEFAULT_SCENE_END_PAUSE_SEC = 0.6;
export const DEFAULT_TRANSITION_DURATION_SEC = 0.35;
export const DEFAULT_DIM_OPACITY = 0.25;
export const DEFAULT_RELEASE_DURATION_SEC = 0.25;
export const DEFAULT_EMPHASIS_COLOR = "#0F766E";
export const DEFAULT_EMPHASIS_DRAW_DURATION_SEC = 0.35;
export const DEFAULT_EMPHASIS_WASH_COLOR = "#F5C54259";

export const DEFAULT_REVEAL_DISTANCE_PT = 12;
export const DEFAULT_REVEAL_STAGGER_SEC = 0;
export const DEFAULT_REVEAL_DURATION_SEC = 0.45;
export const DEFAULT_DRAW_STAGGER_SEC = 0.1;
export const DEFAULT_DRAW_DURATION_SEC = 0.55;
export const DEFAULT_REVEAL_ROWS_DISTANCE_PT = 8;
export const DEFAULT_REVEAL_ROWS_STAGGER_SEC = 0.06;
export const DEFAULT_REVEAL_ROWS_DURATION_SEC = 0.35;

/**
 * Single source of truth for per-preset `revealChart` default timing `(durationSec, staggerSec)`.
 *
 * @internal
 */
export const DEFAULT_REVEAL_CHART_TIMING: Readonly<
  Record<ChartPreset, { readonly durationSec: number; readonly staggerSec: number }>
> = Object.freeze({
  timelineBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  horizontalBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  groupedBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  groupedHorizontalBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  stackedTimelineBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  stackedHorizontalBars: Object.freeze({ durationSec: 0.4, staggerSec: 0.06 }),
  varianceBridge: Object.freeze({ durationSec: 0.45, staggerSec: 0.08 }),
  multiScenarioLines: Object.freeze({ durationSec: 0.55, staggerSec: 0.1 }),
  stackedArea: Object.freeze({ durationSec: 0.6, staggerSec: 0 }),
  footballField: Object.freeze({ durationSec: 0.4, staggerSec: 0.07 }),
  scatter: Object.freeze({ durationSec: 0.35, staggerSec: 0.08 }),
  bubble: Object.freeze({ durationSec: 0.35, staggerSec: 0.08 }),
  pie: Object.freeze({ durationSec: 0.35, staggerSec: 0.06 }),
  donut: Object.freeze({ durationSec: 0.35, staggerSec: 0.06 }),
  treemap: Object.freeze({ durationSec: 0.35, staggerSec: 0.05 }),
  groupedTreemap: Object.freeze({ durationSec: 0.35, staggerSec: 0.05 }),
  sankey: Object.freeze({ durationSec: 0.3, staggerSec: 0.25 }),
});

export const DEFAULT_ATTENTION_RAMP_IN_SEC = 0.2;
export const DEFAULT_EMPHASIS_STROKE_WIDTH = 2.0;
export const DEFAULT_EMPHASIS_PADDING = 4.0;
export const DEFAULT_EMPHASIS_RADIUS = 4.0;
export const DEFAULT_SPAN_EMPHASIS_PADDING = 1.5;
export const DEFAULT_SPAN_UNDERLINE_PADDING = 1.0;
export const DEFAULT_SPAN_EMPHASIS_RADIUS = 2.0;

export const DEFAULT_ZOOM_PADDING_PT = 24;
export const DEFAULT_ZOOM_MAX_ZOOM = 3.5;
export const MAX_CAMERA_ZOOM = 64;
export const DEFAULT_ZOOM_DURATION_SEC = 0.6;
export const CAMERA_BOUNDS_EPS_PT = 1e-3;

export const DEFAULT_SIDECAR_MIN_CHARS_PER_LINE = 10;
export const DEFAULT_SIDECAR_MAX_CHARS_PER_LINE = 42;

export const ESTIMATE_LATIN_WPM = 150;
export const ESTIMATE_CJK_CPM = 250;
export const DEFAULT_MAX_WPM = 190;
export const DEFAULT_MAX_CJK_CHARS_PER_MIN = 320;
export const DEFAULT_MAX_STATIC_HOLD_SEC = 8.0;

// ---------------------------------------------------------------------------
// Core storyboard, voice & video configuration specs
// ---------------------------------------------------------------------------

export type IndexOrName = number | string;

export type VoiceSpec =
  | {
      readonly provider: "gemini";
      readonly model?: string;
      readonly voiceId: string;
      readonly speed?: number;
      readonly style?: string;
      readonly languageCode?: string;
    }
  | {
      readonly provider: "elevenlabs";
      readonly model?: string;
      readonly voiceId: string;
      readonly speed?: number;
      readonly continuity?: boolean;
    }
  | {
      readonly provider: "openai";
      readonly model?: string;
      readonly voiceId: string;
      readonly speed?: number;
      readonly baseUrl?: string;
      readonly instructions?: string;
    }
  | {
      readonly provider: "prerecorded";
      readonly baseDir?: string;
    };

export interface StoryboardMusicSpec {
  readonly file: string;
  readonly volumeDb?: number;
  readonly duckDb?: number;
  readonly fadeInSec?: number;
  readonly fadeOutSec?: number;
  readonly loop?: boolean;
  readonly startOffsetSec?: number;
  readonly duckAttackSec?: number;
  readonly duckReleaseSec?: number;
  readonly duckHoldSec?: number;
}

export interface StoryboardDefaultsSpec {
  readonly beatPauseSec?: number;
  readonly sceneEndPauseSec?: number;
  readonly transitionDurationSec?: number;
  readonly dimOpacity?: number;
  readonly releaseDurationSec?: number;
  readonly emphasisColor?: string;
  readonly emphasisWashColor?: string;
}

export type SceneTransitionSpec =
  | { readonly type: "cut" }
  | { readonly type: "fade"; readonly durationSec?: number }
  | { readonly type: "slide"; readonly direction: SlideDirection; readonly durationSec?: number };

export interface VideoConfig {
  readonly widthPx: number;
  readonly heightPx: number;
  readonly fps: number;
}

export const VIDEO_PRESETS = Object.freeze({
  "1080p": Object.freeze({ widthPx: 1920, heightPx: 1080, fps: 30 }),
  vertical1080p: Object.freeze({ widthPx: 1080, heightPx: 1920, fps: 30 }),
  square1080p: Object.freeze({ widthPx: 1080, heightPx: 1080, fps: 30 }),
  portrait4x5: Object.freeze({ widthPx: 1080, heightPx: 1350, fps: 30 }),
} as const satisfies Readonly<Record<string, VideoConfig>>);

// ---------------------------------------------------------------------------
// Canonical target selectors (14 FrameTarget-backed + pure-TS composite sankeyPath; 16 ChartTarget kinds)
// ---------------------------------------------------------------------------

export type ChartMarkSelector =
  | number
  | { readonly kind: ChartMarkKind; readonly index?: number }
  | { readonly label: string; readonly kind?: ChartMarkKind };

export type SankeyNodeSelector = { readonly nodeId: string } | { readonly label: string };

export type ChartTargetSelector =
  | { readonly kind: "bar"; readonly category: IndexOrName }
  | { readonly kind: "groupedBar"; readonly category: IndexOrName; readonly series: IndexOrName }
  | {
      readonly kind: "stackedSegment";
      readonly category: IndexOrName;
      readonly series: IndexOrName;
    }
  | { readonly kind: "stackCategory"; readonly category: IndexOrName }
  | { readonly kind: "bridgeStep"; readonly step: IndexOrName }
  | { readonly kind: "series"; readonly series: IndexOrName }
  | { readonly kind: "range"; readonly range: IndexOrName }
  | { readonly kind: "xyPoint"; readonly series: IndexOrName; readonly point: IndexOrName }
  | { readonly kind: "slice"; readonly slice: IndexOrName }
  | { readonly kind: "donutCenter" }
  | { readonly kind: "tile"; readonly group?: IndexOrName; readonly item: IndexOrName }
  | { readonly kind: "treemapGroup"; readonly group: IndexOrName }
  | { readonly kind: "sankeyStage"; readonly stage: IndexOrName }
  | { readonly kind: "sankeyNode"; readonly node: SankeyNodeSelector }
  | { readonly kind: "sankeyLink"; readonly sourceId: string; readonly targetId: string }
  | { readonly kind: "mark"; readonly mark: ChartMarkSelector };

export type DiagramConnectorSelector =
  | number
  | { readonly fromAnchor: string; readonly toAnchor: string }
  | { readonly fromAnchor: string };

export type DiagramLabelSelector = number | { readonly elementId: string };

export type TargetSelector =
  | { readonly type: "node"; readonly id: string }
  | { readonly type: "span"; readonly id: string }
  | { readonly type: "chartRole"; readonly id: string; readonly role: ChartRole }
  | {
      readonly type: "chart";
      readonly id: string;
      readonly target: ChartTargetSelector;
      readonly part?: ChartPart;
    }
  | { readonly type: "tableHeaderRow"; readonly id: string; readonly row: IndexOrName }
  | { readonly type: "tableBodyRow"; readonly id: string; readonly row: IndexOrName }
  | { readonly type: "tableColumn"; readonly id: string; readonly column: IndexOrName }
  | {
      readonly type: "tableCell";
      readonly id: string;
      readonly section?: TableSection;
      readonly row: IndexOrName;
      readonly column: IndexOrName;
    }
  | { readonly type: "listItem"; readonly id: string; readonly item: IndexOrName }
  | { readonly type: "diagramAnchor"; readonly id: string; readonly anchor: string }
  | {
      readonly type: "diagramConnector";
      readonly id: string;
      readonly connector: DiagramConnectorSelector;
    }
  | {
      readonly type: "diagramBusBranch";
      readonly id: string;
      readonly connector: DiagramConnectorSelector;
      readonly branch: IndexOrName;
    }
  | {
      readonly type: "diagramConnectorLabel";
      readonly id: string;
      readonly connector: DiagramConnectorSelector;
      readonly branch?: IndexOrName;
      readonly label: DiagramLabelSelector;
    }
  | {
      readonly type: "svgElement";
      readonly id: string;
      readonly elementId: string;
    }
  | {
      readonly type: "sankeyPath";
      readonly id: string;
      readonly nodes: readonly SankeyNodeSelector[];
    };

// ---------------------------------------------------------------------------
// Closed 7-action editorial motion vocabulary (4 entrances + 2 attention + 1 camera)
// ---------------------------------------------------------------------------

export type RevealDirection = "none" | "up" | "down" | "left" | "right";
export type RevealChartOrder = "category" | "series";
export type AttentionUntil = "nextBeat" | "sceneEnd";

export type ActionSpec =
  // Entrances (4)
  | {
      readonly effect: "reveal";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly from?: RevealDirection;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "revealRows";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly includeHeader?: boolean;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "revealChart";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly order?: RevealChartOrder;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "draw";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly fillMode?: SvgDrawFillMode;
      readonly order?: SvgDrawOrder;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  // Attention (2)
  | {
      readonly effect: "highlight";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly rect?: Rect;
      readonly dimOpacity?: number;
      readonly padding?: number;
      readonly radius?: number;
      readonly until?: AttentionUntil;
      readonly untilAt?: number;
      readonly at?: number;
      readonly delaySec?: number;
    }
  | {
      readonly effect: "emphasisBox";
      readonly target?: TargetSelector;
      readonly rect?: Rect;
      readonly style?: EmphasisStyle;
      readonly strokeColor?: string;
      readonly strokeWidth?: number;
      readonly fillColor?: string;
      readonly fillBlend?: EmphasisFillBlend;
      readonly padding?: number;
      readonly radius?: number;
      readonly durationSec?: number;
      readonly until?: AttentionUntil;
      readonly untilAt?: number;
      readonly at?: number;
      readonly delaySec?: number;
    }
  // Camera (1)
  | {
      readonly effect: "zoom";
      readonly target?: TargetSelector;
      readonly targets?: readonly TargetSelector[];
      readonly rect?: Rect;
      readonly paddingPt?: number;
      readonly maxZoom?: number;
      readonly until?: AttentionUntil;
      readonly untilAt?: number;
      readonly at?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    };

export interface BeatSpec {
  readonly id?: string;
  readonly caption?: string;
  readonly say?: string;
  readonly audioFile?: string;
  readonly durationSec?: number;
  readonly pauseAfter?: number;
  readonly actions?: readonly ActionSpec[];
}

export interface SceneSpec {
  readonly id?: string;
  readonly pageId: string;
  readonly transition?: SceneTransitionSpec;
  readonly beats: readonly BeatSpec[];
}

export interface StoryboardSpec {
  readonly video?: VideoConfig;
  readonly voice?: VoiceSpec;
  readonly music?: StoryboardMusicSpec;
  readonly pronunciations?: Readonly<Record<string, string>>;
  readonly defaults?: StoryboardDefaultsSpec;
  readonly targetDurationSec?: number;
  readonly scenes: readonly SceneSpec[];
}

// ---------------------------------------------------------------------------
// Pronunciation, timeline, sidecar & audit DTOs
// ---------------------------------------------------------------------------

export interface ResolvedBeatSpeech {
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly beatKey: string;
  readonly beatId?: string;
  readonly captionText?: string;
  readonly spokenText?: string;
}

export type BeatDurationInput =
  | readonly (readonly number[])[]
  | Readonly<Record<string, number>>
  | ReadonlyMap<string, number>;

export interface SolveVideoTimelineInput {
  readonly storyboard: StoryboardSpec;
  readonly targets: DocumentTargets;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
  readonly estimateMissingDurations?: boolean;
}

export type RenderUnit =
  | {
      readonly type: "frame";
      readonly page: number;
      readonly pageId: string;
      readonly sceneIndex: number;
      readonly state: FrameState;
    }
  | {
      readonly type: "transition";
      readonly fromPage: number;
      readonly fromPageId: string;
      readonly fromSceneIndex: number;
      readonly toPage: number;
      readonly toPageId: string;
      readonly toSceneIndex: number;
      readonly transition: TransitionSpec;
    };

export interface FrameRun {
  readonly startFrame: number;
  readonly repeatCount: number;
  readonly isStaticHold: boolean;
  readonly unit: RenderUnit;
}

export interface SolvedBeat {
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly beatKey: string;
  readonly beatId?: string;
  readonly startFrame: number;
  readonly speechEndFrame: number;
  readonly endFrame: number;
  readonly startSec: number;
  readonly speechEndSec: number;
  readonly endSec: number;
  readonly speechDurationSec: number;
  readonly pauseAfterSec: number;
  readonly exactSilencePadSec: number;
  readonly captionText?: string;
  readonly spokenText?: string;
}

export interface SolvedScene {
  readonly sceneIndex: number;
  readonly sceneId?: string;
  readonly page: number;
  readonly pageId: string;
  readonly startFrame: number;
  readonly transitionStartFrame: number;
  readonly endFrame: number;
  readonly startSec: number;
  readonly transitionStartSec: number;
  readonly endSec: number;
  readonly transitionFrames: number;
  readonly transition: SceneTransitionSpec;
  readonly beats: readonly SolvedBeat[];
}

export interface SolvedVideoTimeline {
  readonly video: VideoConfig;
  readonly totalFrames: number;
  readonly durationSec: number;
  readonly scenes: readonly SolvedScene[];
  readonly renderPlan: readonly FrameRun[];
  readonly uniqueRenderUnits: number;
  readonly activeFrames: number;
  readonly staticHoldFrames: number;
  readonly transitionFrames: number;
  stateAt(frame: number): RenderUnit;
}

export interface CaptionCue {
  readonly index: number;
  readonly id?: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly startSec: number;
  readonly endSec: number;
  readonly text: string;
}

export interface SidecarFormatOptions {
  readonly maxCharsPerLine?: number;
}

export const VIDEO_AUDIT_DIAGNOSTIC_CODES = Object.freeze([
  // Hard errors
  "EMPTY_STORYBOARD",
  "EMPTY_SCENE",
  "INVALID_VIDEO_CONFIG",
  "UNKNOWN_PAGE_ID",
  "UNKNOWN_TARGET",
  "AMBIGUOUS_TARGET",
  "INCOMPATIBLE_ACTION_TARGET",
  "DUPLICATE_ENTRANCE",
  "CONFLICTING_ACTION",
  "INVALID_TRANSITION_DURATION",
  "INVALID_BEAT_TIMING",
  "MISSING_BEAT_DURATION",
  // Advisory warnings
  "UNREFERENCED_TARGET",
  "HIGH_SPEECH_PACE",
  "LONG_STATIC_HOLD",
  "DURATION_BUDGET_EXCEEDED",
  "ACTION_EXCEEDS_BEAT",
  "ATTENTION_BEFORE_ENTRANCE",
] as const);

export type VideoAuditDiagnosticCode = (typeof VIDEO_AUDIT_DIAGNOSTIC_CODES)[number];

const VIDEO_AUDIT_DIAGNOSTIC_CODE_SET: ReadonlySet<string> = new Set(VIDEO_AUDIT_DIAGNOSTIC_CODES);

export function isVideoAuditDiagnosticCode(value: unknown): value is VideoAuditDiagnosticCode {
  return typeof value === "string" && VIDEO_AUDIT_DIAGNOSTIC_CODE_SET.has(value);
}

export interface VideoAuditDiagnostic {
  readonly code: VideoAuditDiagnosticCode;
  readonly severity: Severity;
  readonly sceneIndex?: number;
  readonly beatIndex?: number;
  readonly pageId?: string;
  readonly target?: string;
  readonly message: string;
}

export interface VideoAuditThresholds {
  readonly maxWpm?: number;
  readonly maxCjkCharsPerMin?: number;
  readonly maxStaticHoldSec?: number;
  readonly targetDurationSec?: number;
  readonly warnUnreferencedTargets?: boolean;
}

export interface AuditVideoTimelineInput extends SolveVideoTimelineInput {
  readonly thresholds?: VideoAuditThresholds;
}

export interface VideoAuditBeatEntry {
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly beatKey: string;
  readonly beatId?: string;
  readonly startSec?: number;
  readonly speechEndSec?: number;
  readonly endSec?: number;
  readonly speechDurationSec?: number;
  readonly pauseAfterSec?: number;
  readonly exactSilencePadSec?: number;
  readonly captionText?: string;
  readonly spokenText?: string;
  readonly actions: readonly string[];
}

export interface VideoAuditSceneEntry {
  readonly sceneIndex: number;
  readonly sceneId?: string;
  readonly page?: number;
  readonly pageId: string;
  readonly startSec?: number;
  readonly endSec?: number;
  readonly transition: SceneTransitionSpec;
  readonly beats: readonly VideoAuditBeatEntry[];
}

export interface VideoAuditReport {
  readonly hasErrors: boolean;
  readonly errorCount: number;
  readonly warningCount: number;
  readonly video: VideoConfig;
  readonly totalDurationSec?: number;
  readonly totalFrames?: number;
  readonly uniqueRenderUnits?: number;
  readonly activeFrames?: number;
  readonly staticHoldFrames?: number;
  readonly transitionFrames?: number;
  readonly scenes: readonly VideoAuditSceneEntry[];
  readonly unreferencedTargets: readonly { readonly pageId: string; readonly nodeId: string }[];
  readonly diagnostics: readonly VideoAuditDiagnostic[];
}
