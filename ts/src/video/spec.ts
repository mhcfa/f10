/**
 * Canonical storyboard DSL, target-selector, motion action, video config, timeline,
 * sidecar, and audit DTO contracts for `f10` structured video authoring.
 *
 * Pure ES2023 browser-safe TypeScript with zero host runtime, I/O, or WASM coupling.
 */

import type { ChartMarkKind, DocumentTargets, Rect } from "../audit.js";
import type { Severity } from "../diagnostics.js";
import type { StrokeStyle } from "../spec.js";
import type {
  ArrowheadReveal,
  ChartPart,
  ChartRole,
  FrameState,
  MarkerReveal,
  SlideDirection,
  StrokeRevealMode,
  TextCursor,
  TextFillCheckReport,
  TextFillFit,
  TextRevealUnit,
  TransitionSpec,
  WipeDirection,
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

export const DEFAULT_CAPTION_MAX_LINES = 2;

export const DEFAULT_BEAT_PAUSE_SEC = 0.35;
export const DEFAULT_SCENE_END_PAUSE_SEC = 0.6;
export const DEFAULT_TRANSITION_DURATION_SEC = 0.35;
export const DEFAULT_DIM_OPACITY = 0.25;
export const DEFAULT_RELEASE_DURATION_SEC = 0.25;
export const DEFAULT_EMPHASIS_COLOR = "#0F766E";

export const DEFAULT_REVEAL_DISTANCE_PT = 12;
export const DEFAULT_REVEAL_DURATION_SEC = 0.45;
export const DEFAULT_POP_IN_FROM_SCALE = 0.85;
export const DEFAULT_POP_IN_OVERSHOOT = 1.04;
export const DEFAULT_POP_IN_DURATION_SEC = 0.4;
export const DEFAULT_WIPE_DURATION_SEC = 0.5;
export const DEFAULT_TYPEWRITER_MIN_DURATION_SEC = 0.1;
export const DEFAULT_GROW_BARS_STAGGER_SEC = 0.06;
export const DEFAULT_GROW_BARS_DURATION_SEC = 0.4;
export const DEFAULT_STEP_BRIDGE_STAGGER_SEC = 0.08;
export const DEFAULT_STEP_BRIDGE_DURATION_SEC = 0.45;
export const DEFAULT_DRAW_LINE_STAGGER_SEC = 0.12;
export const DEFAULT_DRAW_LINE_DURATION_SEC = 0.65;
export const DEFAULT_DRAW_CONNECTOR_STAGGER_SEC = 0.08;
export const DEFAULT_DRAW_CONNECTOR_DURATION_SEC = 0.55;
export const DEFAULT_REVEAL_ROWS_DISTANCE_PT = 8;
export const DEFAULT_REVEAL_ROWS_STAGGER_SEC = 0.06;
export const DEFAULT_REVEAL_ROWS_DURATION_SEC = 0.35;

export const DEFAULT_ATTENTION_RAMP_IN_SEC = 0.2;
export const DEFAULT_EMPHASIS_STROKE_WIDTH = 2.0;
export const DEFAULT_EMPHASIS_PADDING = 4.0;
export const DEFAULT_EMPHASIS_RADIUS = 4.0;
export const DEFAULT_EMPHASIS_PULSE_AMPLITUDE = 0.02;
export const DEFAULT_EMPHASIS_PULSE_PERIOD_SEC = 1.2;

export const DEFAULT_PULSE_SCALE = 1.06;
export const DEFAULT_PULSE_DURATION_SEC = 0.45;

export const DEFAULT_KEN_BURNS_FROM_SCALE = 1.0;
export const DEFAULT_KEN_BURNS_TO_SCALE = 1.06;

export const DEFAULT_SIDECAR_MIN_CHARS_PER_LINE = 10;
export const DEFAULT_SIDECAR_MAX_CHARS_PER_LINE = 42;

export const ESTIMATE_LATIN_WPM = 150;
export const ESTIMATE_CJK_CPM = 250;
export const DEFAULT_MAX_WPM = 190;
export const DEFAULT_MAX_CJK_CHARS_PER_MIN = 320;
export const DEFAULT_MAX_STATIC_HOLD_SEC = 8.0;

// ---------------------------------------------------------------------------
// Core storyboard, voice, caption & video configuration specs
// ---------------------------------------------------------------------------

export type IndexOrName = number | string;

export type StoryboardCaptionMode = "sidecar" | "slot" | "none";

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

export interface StoryboardCaptionsSpec {
  readonly mode?: StoryboardCaptionMode;
  readonly target?: string;
  readonly fit?: TextFillFit;
  readonly hideWhenEmpty?: boolean;
  readonly maxLines?: number;
}

export interface SceneCaptionsSpec {
  readonly mode?: StoryboardCaptionMode;
  readonly target?: string;
  readonly fit?: TextFillFit;
  readonly hideWhenEmpty?: boolean;
  readonly maxLines?: number;
}

export interface StoryboardDefaultsSpec {
  readonly beatPauseSec?: number;
  readonly sceneEndPauseSec?: number;
  readonly transitionDurationSec?: number;
  readonly dimOpacity?: number;
  readonly releaseDurationSec?: number;
  readonly emphasisColor?: string;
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

export const VIDEO_PRESETS = {
  "1080p": { widthPx: 1920, heightPx: 1080, fps: 30 },
  "720pDraft": { widthPx: 1280, heightPx: 720, fps: 15 },
  vertical1080p: { widthPx: 1080, heightPx: 1920, fps: 30 },
  square1080p: { widthPx: 1080, heightPx: 1080, fps: 30 },
  portrait4x5: { widthPx: 1080, heightPx: 1350, fps: 30 },
} as const satisfies Readonly<Record<string, VideoConfig>>;

// ---------------------------------------------------------------------------
// Canonical target selectors (1:1 with FrameTarget's 10 variants + ChartTarget's 16)
// ---------------------------------------------------------------------------

export type ChartMarkSelector =
  | { readonly by: "markIndex"; readonly markIndex: number }
  | { readonly by: "kindIndex"; readonly kind: ChartMarkKind; readonly index: number }
  | { readonly by: "kind"; readonly kind: ChartMarkKind }
  | { readonly by: "label"; readonly label: string; readonly kind?: ChartMarkKind };

export type SankeyNodeSelector =
  | { readonly by: "id"; readonly nodeId: string }
  | { readonly by: "label"; readonly label: string };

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
  | { readonly by: "index"; readonly index: number }
  | { readonly by: "edge"; readonly fromAnchor: string; readonly toAnchor: string }
  | { readonly by: "bus"; readonly fromAnchor: string };

export type DiagramLabelSelector =
  | { readonly by: "index"; readonly index: number }
  | { readonly by: "elementId"; readonly elementId: string };

export type TargetSelector =
  | { readonly type: "node"; readonly id: string }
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
  | { readonly type: "listItem"; readonly id: string; readonly item: IndexOrName }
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
    };

// ---------------------------------------------------------------------------
// Closed 14-action editorial motion vocabulary
// ---------------------------------------------------------------------------

export type RevealDirection = "none" | "up" | "down" | "left" | "right";
export type GrowBarsOrder = "category" | "series";
export type AttentionUntil = "nextBeat" | "sceneEnd";

export type ActionSpec =
  // Entrances (9)
  | {
      readonly effect: "reveal";
      readonly target: TargetSelector;
      readonly from?: RevealDirection;
      readonly distancePt?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "popIn";
      readonly target: TargetSelector;
      readonly fromScale?: number;
      readonly overshoot?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "wipe";
      readonly target: TargetSelector;
      readonly direction?: WipeDirection;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "typewriter";
      readonly target: TargetSelector;
      readonly unit?: TextRevealUnit;
      readonly cursor?: boolean | TextCursor;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "growBars";
      readonly target: TargetSelector;
      readonly order?: GrowBarsOrder;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "stepBridge";
      readonly target: TargetSelector;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "drawLine";
      readonly target: TargetSelector;
      readonly mode?: StrokeRevealMode;
      readonly arrowhead?: ArrowheadReveal;
      readonly markers?: MarkerReveal;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "drawConnector";
      readonly target: TargetSelector;
      readonly mode?: StrokeRevealMode;
      readonly arrowhead?: ArrowheadReveal;
      readonly includeLabels?: boolean;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  | {
      readonly effect: "revealRows";
      readonly target: TargetSelector;
      readonly includeHeader?: boolean;
      readonly groupSubtrees?: boolean;
      readonly distancePt?: number;
      readonly staggerSec?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  // Attention (4)
  | {
      readonly effect: "highlight";
      readonly target: TargetSelector;
      readonly dimOpacity?: number;
      readonly until?: AttentionUntil;
      readonly delaySec?: number;
      readonly rampInSec?: number;
      readonly releaseDurationSec?: number;
    }
  | {
      readonly effect: "focusRow";
      readonly target: TargetSelector;
      readonly dimOpacity?: number;
      readonly until?: AttentionUntil;
      readonly delaySec?: number;
      readonly rampInSec?: number;
      readonly releaseDurationSec?: number;
    }
  | {
      readonly effect: "emphasisBox";
      readonly target?: TargetSelector;
      readonly rect?: Rect;
      readonly strokeColor?: string;
      readonly strokeWidth?: number;
      readonly strokeStyle?: StrokeStyle;
      readonly fillColor?: string;
      readonly padding?: number;
      readonly radius?: number;
      readonly pulse?: boolean;
      readonly until?: AttentionUntil;
      readonly delaySec?: number;
      readonly rampInSec?: number;
      readonly releaseDurationSec?: number;
    }
  | {
      readonly effect: "pulse";
      readonly target: TargetSelector;
      readonly scale?: number;
      readonly rotateDeg?: number;
      readonly count?: number;
      readonly delaySec?: number;
      readonly durationSec?: number;
    }
  // Continuous media (1)
  | {
      readonly effect: "kenBurns";
      readonly target: TargetSelector;
      readonly fromScale?: number;
      readonly toScale?: number;
      readonly fromPanX?: number;
      readonly toPanX?: number;
      readonly fromPanY?: number;
      readonly toPanY?: number;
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
  readonly captions?: SceneCaptionsSpec;
  readonly beats: readonly BeatSpec[];
}

export interface StoryboardSpec {
  readonly voice?: VoiceSpec;
  readonly pronunciations?: Readonly<Record<string, string>>;
  readonly captions?: StoryboardCaptionsSpec;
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
  readonly captionMode: StoryboardCaptionMode;
  readonly captionTarget?: string;
  readonly captionFit?: TextFillFit;
  readonly captionHideWhenEmpty?: boolean;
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
  readonly defaultCaptionMode: StoryboardCaptionMode;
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

export const VIDEO_AUDIT_DIAGNOSTIC_CODES = [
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
  "CAPTION_MISSING_GLYPH",
  "CAPTION_OVERFLOW",
  // Advisory warnings
  "UNREFERENCED_TARGET",
  "CAPTION_LINE_LIMIT_EXCEEDED",
  "HIGH_SPEECH_PACE",
  "LONG_STATIC_HOLD",
  "DURATION_BUDGET_EXCEEDED",
  "ACTION_EXCEEDS_BEAT",
  "ATTENTION_BEFORE_ENTRANCE",
] as const;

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
}

export interface AuditVideoTimelineInput extends SolveVideoTimelineInput {
  readonly captionReport?: TextFillCheckReport;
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
  readonly captionMode: StoryboardCaptionMode;
  readonly captionTarget?: string;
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
  readonly defaultCaptionMode: StoryboardCaptionMode;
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
