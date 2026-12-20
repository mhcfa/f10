/**
 * Strict validating DSL builders and 25 typed target-selector builders for `f10` storyboards.
 *
 * Reuses `ts/src/validate.ts` strict own-key/plain-object validation and throws
 * `F10Error("INVALID_VALUE", ..., { astPath? })` on unknown own keys, prototype-chain
 * lookups, malformed values, non-finite numbers, or cyclic inputs.
 */

import type {
  ArrowheadReveal,
  CaptionStyle,
  ChartMarkKind,
  ChartPart,
  ChartRole,
  MarkerReveal,
  Rect,
  SafeZoneRect,
  SlideDirection,
  StrokeRevealMode,
  TextCursor,
  TextRevealUnit,
  WipeDirection,
} from "../audit.js";
import { F10Error, formatUnknownValue } from "../errors.js";
import type { StrokeStyle, TextAlign } from "../spec.js";
import {
  assertAllowedKeys,
  assertArrayInput,
  assertObjectInput,
  assertObjectWithKeys,
  defineDataProperty,
  formatMapKey,
  getOwnProperty,
  joinAstPath,
  keysOf,
  normalizeFiniteNumber,
  withCycleGuard,
} from "../validate.js";
import { normalizeZero } from "./easing.js";
import { MAX_VOICE_SPEED, MIN_VOICE_SPEED } from "./spec.js";
import type {
  ActionSpec,
  AttentionUntil,
  BeatSpec,
  ChartMarkSelector,
  ChartTargetSelector,
  DiagramConnectorSelector,
  DiagramLabelSelector,
  GrowBarsOrder,
  IndexOrName,
  RevealDirection,
  SankeyNodeSelector,
  SceneCaptionsSpec,
  SceneSpec,
  SceneTransitionSpec,
  StoryboardCaptionMode,
  StoryboardCaptionsSpec,
  StoryboardDefaultsSpec,
  StoryboardSpec,
  TargetSelector,
  VoiceSpec,
} from "./spec.js";

// ---------------------------------------------------------------------------
// Public builder input types
// ---------------------------------------------------------------------------

export type SceneTransitionInput = "cut" | "fade" | SceneTransitionSpec;

export type BeatInput = BeatSpec;

export interface SceneInput {
  readonly id?: string;
  readonly pageId: string;
  readonly transition?: SceneTransitionInput;
  readonly captions?: SceneCaptionsSpec;
  readonly beats: readonly BeatInput[];
}

export interface StoryboardInput {
  readonly voice?: VoiceSpec;
  readonly pronunciations?: Readonly<Record<string, string>>;
  readonly captions?: StoryboardCaptionsSpec;
  readonly defaults?: StoryboardDefaultsSpec;
  readonly targetDurationSec?: number;
  readonly scenes: readonly SceneInput[];
}

export type ChartMarkSelectorInput =
  | ChartMarkSelector
  | { readonly kind: ChartMarkKind; readonly index: number }
  | { readonly kind: ChartMarkKind }
  | { readonly label: string; readonly kind?: ChartMarkKind };

export type SankeyNodeSelectorInput =
  | string
  | SankeyNodeSelector
  | { readonly nodeId: string }
  | { readonly label: string };

export type DiagramConnectorSelectorInput =
  | number
  | DiagramConnectorSelector
  | { readonly fromAnchor: string; readonly toAnchor: string }
  | { readonly fromAnchor: string };

export type DiagramLabelSelectorInput =
  | number
  | DiagramLabelSelector
  | { readonly elementId: string };

// ---------------------------------------------------------------------------
// Closed enum & key sets
// ---------------------------------------------------------------------------

const HEX_COLOR_RE = /^#(?:[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})$/;

const STORYBOARD_CAPTION_MODES: ReadonlySet<StoryboardCaptionMode> = new Set([
  "outerBar",
  "safeZone",
  "sidecar",
  "none",
]);

const TEXT_ALIGNS: ReadonlySet<TextAlign> = new Set(["start", "center", "end"]);
const STROKE_STYLES: ReadonlySet<StrokeStyle> = new Set(["solid", "dashed", "dotted"]);
const SLIDE_DIRECTIONS: ReadonlySet<SlideDirection> = new Set(["left", "right", "up", "down"]);
const REVEAL_DIRECTIONS: ReadonlySet<RevealDirection> = new Set([
  "none",
  "up",
  "down",
  "left",
  "right",
]);
const WIPE_DIRECTIONS: ReadonlySet<WipeDirection> = new Set([
  "leftToRight",
  "rightToLeft",
  "topToBottom",
  "bottomToTop",
]);
const TEXT_REVEAL_UNITS: ReadonlySet<TextRevealUnit> = new Set(["char", "word", "line"]);
const GROW_BARS_ORDERS: ReadonlySet<GrowBarsOrder> = new Set(["category", "series"]);
const STROKE_REVEAL_MODES: ReadonlySet<StrokeRevealMode> = new Set(["sequential", "perSubpath"]);
const ARROWHEAD_REVEALS: ReadonlySet<ArrowheadReveal> = new Set(["lateFade", "trackTip", "hidden"]);
const MARKER_REVEALS: ReadonlySet<MarkerReveal> = new Set(["atEnd", "alongStroke", "explicit"]);
const ATTENTION_UNTILS: ReadonlySet<AttentionUntil> = new Set(["nextBeat", "sceneEnd"]);
const CHART_ROLES: ReadonlySet<ChartRole> = new Set(["chrome", "data", "mark"]);
const CHART_PARTS: ReadonlySet<ChartPart> = new Set([
  "shape",
  "stroke",
  "connector",
  "marker",
  "arrowhead",
  "leader",
  "label",
  "backdrop",
]);
const CHART_MARK_KINDS: ReadonlySet<ChartMarkKind> = new Set([
  "referenceLine",
  "categoryLine",
  "band",
  "pointMarker",
  "callout",
  "growthArrow",
  "lineOverlay",
]);

const STORYBOARD_KEYS = keysOf<StoryboardSpec>({
  voice: true,
  pronunciations: true,
  captions: true,
  defaults: true,
  targetDurationSec: true,
  scenes: true,
});

const SCENE_KEYS = keysOf<SceneSpec>({
  id: true,
  pageId: true,
  transition: true,
  captions: true,
  beats: true,
});

const BEAT_KEYS = keysOf<BeatSpec>({
  id: true,
  caption: true,
  say: true,
  audioFile: true,
  durationSec: true,
  pauseAfter: true,
  actions: true,
});

const STORYBOARD_CAPTIONS_KEYS = keysOf<StoryboardCaptionsSpec>({
  mode: true,
  style: true,
  maxLines: true,
});

const SCENE_CAPTIONS_KEYS = keysOf<SceneCaptionsSpec>({
  mode: true,
  style: true,
});

const CAPTION_STYLE_KEYS = keysOf<CaptionStyle>({
  fontFamilies: true,
  fontSize: true,
  fontWeight: true,
  italic: true,
  leading: true,
  textColor: true,
  backgroundColor: true,
  borderColor: true,
  align: true,
  barHeightRatio: true,
  safeZone: true,
});

const SAFE_ZONE_RECT_KEYS = keysOf<SafeZoneRect>({
  x: true,
  y: true,
  width: true,
  height: true,
});

const STORYBOARD_DEFAULTS_KEYS = keysOf<StoryboardDefaultsSpec>({
  beatPauseSec: true,
  sceneEndPauseSec: true,
  transitionDurationSec: true,
  dimOpacity: true,
  releaseDurationSec: true,
  emphasisColor: true,
});

const VOICE_GEMINI_KEYS = keysOf<Extract<VoiceSpec, { provider: "gemini" }>>({
  provider: true,
  model: true,
  voiceId: true,
  speed: true,
  style: true,
  languageCode: true,
});
const VOICE_ELEVENLABS_KEYS = keysOf<Extract<VoiceSpec, { provider: "elevenlabs" }>>({
  provider: true,
  model: true,
  voiceId: true,
  speed: true,
  continuity: true,
});
const VOICE_OPENAI_KEYS = keysOf<Extract<VoiceSpec, { provider: "openai" }>>({
  provider: true,
  model: true,
  voiceId: true,
  speed: true,
  baseUrl: true,
  instructions: true,
});
const VOICE_PRERECORDED_KEYS = keysOf<Extract<VoiceSpec, { provider: "prerecorded" }>>({
  provider: true,
  baseDir: true,
});

const TRANSITION_CUT_KEYS = keysOf<Extract<SceneTransitionSpec, { type: "cut" }>>({
  type: true,
});
const TRANSITION_FADE_KEYS = keysOf<Extract<SceneTransitionSpec, { type: "fade" }>>({
  type: true,
  durationSec: true,
});
const TRANSITION_SLIDE_KEYS = keysOf<Extract<SceneTransitionSpec, { type: "slide" }>>({
  type: true,
  direction: true,
  durationSec: true,
});

const TEXT_CURSOR_KEYS = keysOf<TextCursor>({ width: true, color: true, opacity: true });
const RECT_KEYS = keysOf<Rect>({ x: true, y: true, width: true, height: true });

const ACTION_KEYS_REVEAL = keysOf<Extract<ActionSpec, { effect: "reveal" }>>({
  effect: true,
  target: true,
  from: true,
  distancePt: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_POP_IN = keysOf<Extract<ActionSpec, { effect: "popIn" }>>({
  effect: true,
  target: true,
  fromScale: true,
  overshoot: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_WIPE = keysOf<Extract<ActionSpec, { effect: "wipe" }>>({
  effect: true,
  target: true,
  direction: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_TYPEWRITER = keysOf<Extract<ActionSpec, { effect: "typewriter" }>>({
  effect: true,
  target: true,
  unit: true,
  cursor: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_GROW_BARS = keysOf<Extract<ActionSpec, { effect: "growBars" }>>({
  effect: true,
  target: true,
  order: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_STEP_BRIDGE = keysOf<Extract<ActionSpec, { effect: "stepBridge" }>>({
  effect: true,
  target: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_DRAW_LINE = keysOf<Extract<ActionSpec, { effect: "drawLine" }>>({
  effect: true,
  target: true,
  mode: true,
  arrowhead: true,
  markers: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_DRAW_CONNECTOR = keysOf<Extract<ActionSpec, { effect: "drawConnector" }>>({
  effect: true,
  target: true,
  mode: true,
  arrowhead: true,
  includeLabels: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_REVEAL_ROWS = keysOf<Extract<ActionSpec, { effect: "revealRows" }>>({
  effect: true,
  target: true,
  includeHeader: true,
  groupSubtrees: true,
  distancePt: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_HIGHLIGHT = keysOf<Extract<ActionSpec, { effect: "highlight" }>>({
  effect: true,
  target: true,
  dimOpacity: true,
  until: true,
  delaySec: true,
  rampInSec: true,
  releaseDurationSec: true,
});
const ACTION_KEYS_FOCUS_ROW = keysOf<Extract<ActionSpec, { effect: "focusRow" }>>({
  effect: true,
  target: true,
  dimOpacity: true,
  until: true,
  delaySec: true,
  rampInSec: true,
  releaseDurationSec: true,
});
const ACTION_KEYS_EMPHASIS_BOX = keysOf<Extract<ActionSpec, { effect: "emphasisBox" }>>({
  effect: true,
  target: true,
  rect: true,
  strokeColor: true,
  strokeWidth: true,
  strokeStyle: true,
  fillColor: true,
  padding: true,
  radius: true,
  pulse: true,
  until: true,
  delaySec: true,
  rampInSec: true,
  releaseDurationSec: true,
});
const ACTION_KEYS_PULSE = keysOf<Extract<ActionSpec, { effect: "pulse" }>>({
  effect: true,
  target: true,
  scale: true,
  rotateDeg: true,
  count: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_KEN_BURNS = keysOf<Extract<ActionSpec, { effect: "kenBurns" }>>({
  effect: true,
  target: true,
  fromScale: true,
  toScale: true,
  fromPanX: true,
  toPanX: true,
  fromPanY: true,
  toPanY: true,
  delaySec: true,
  durationSec: true,
});

const TARGET_NODE_KEYS = keysOf<Extract<TargetSelector, { type: "node" }>>({
  type: true,
  id: true,
});
const TARGET_CHART_ROLE_KEYS = keysOf<Extract<TargetSelector, { type: "chartRole" }>>({
  type: true,
  id: true,
  role: true,
});
const TARGET_CHART_KEYS = keysOf<Extract<TargetSelector, { type: "chart" }>>({
  type: true,
  id: true,
  target: true,
  part: true,
});
const TARGET_TABLE_HEADER_ROW_KEYS = keysOf<Extract<TargetSelector, { type: "tableHeaderRow" }>>({
  type: true,
  id: true,
  row: true,
});
const TARGET_TABLE_BODY_ROW_KEYS = keysOf<Extract<TargetSelector, { type: "tableBodyRow" }>>({
  type: true,
  id: true,
  row: true,
});
const TARGET_TABLE_COL_KEYS = keysOf<Extract<TargetSelector, { type: "tableColumn" }>>({
  type: true,
  id: true,
  column: true,
});
const TARGET_LIST_ITEM_KEYS = keysOf<Extract<TargetSelector, { type: "listItem" }>>({
  type: true,
  id: true,
  item: true,
});
const TARGET_DIAG_CONN_KEYS = keysOf<Extract<TargetSelector, { type: "diagramConnector" }>>({
  type: true,
  id: true,
  connector: true,
});
const TARGET_DIAG_BRANCH_KEYS = keysOf<Extract<TargetSelector, { type: "diagramBusBranch" }>>({
  type: true,
  id: true,
  connector: true,
  branch: true,
});
const TARGET_DIAG_LABEL_KEYS = keysOf<Extract<TargetSelector, { type: "diagramConnectorLabel" }>>({
  type: true,
  id: true,
  connector: true,
  branch: true,
  label: true,
});

const CHART_BAR_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "bar" }>>({
  kind: true,
  category: true,
});
const CHART_GROUPED_BAR_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "groupedBar" }>>({
  kind: true,
  category: true,
  series: true,
});
const CHART_STACKED_SEGMENT_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "stackedSegment" }>>(
  {
    kind: true,
    category: true,
    series: true,
  },
);
const CHART_STACK_CATEGORY_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "stackCategory" }>>({
  kind: true,
  category: true,
});
const CHART_BRIDGE_STEP_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "bridgeStep" }>>({
  kind: true,
  step: true,
});
const CHART_SERIES_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "series" }>>({
  kind: true,
  series: true,
});
const CHART_RANGE_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "range" }>>({
  kind: true,
  range: true,
});
const CHART_XY_POINT_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "xyPoint" }>>({
  kind: true,
  series: true,
  point: true,
});
const CHART_SLICE_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "slice" }>>({
  kind: true,
  slice: true,
});
const CHART_DONUT_CENTER_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "donutCenter" }>>({
  kind: true,
});
const CHART_TILE_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "tile" }>>({
  kind: true,
  group: true,
  item: true,
});
const CHART_TREEMAP_GROUP_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "treemapGroup" }>>({
  kind: true,
  group: true,
});
const CHART_SANKEY_STAGE_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "sankeyStage" }>>({
  kind: true,
  stage: true,
});
const CHART_SANKEY_NODE_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "sankeyNode" }>>({
  kind: true,
  node: true,
});
const CHART_SANKEY_LINK_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "sankeyLink" }>>({
  kind: true,
  sourceId: true,
  targetId: true,
});
const CHART_MARK_KEYS = keysOf<Extract<ChartTargetSelector, { kind: "mark" }>>({
  kind: true,
  mark: true,
});

const GROUPED_BAR_INPUT_KEYS = keysOf<
  Omit<Extract<ChartTargetSelector, { kind: "groupedBar" }>, "kind">
>({
  category: true,
  series: true,
});
const STACKED_SEGMENT_INPUT_KEYS = keysOf<
  Omit<Extract<ChartTargetSelector, { kind: "stackedSegment" }>, "kind">
>({
  category: true,
  series: true,
});
const XY_POINT_INPUT_KEYS = keysOf<Omit<Extract<ChartTargetSelector, { kind: "xyPoint" }>, "kind">>(
  {
    series: true,
    point: true,
  },
);
const TILE_INPUT_KEYS = keysOf<Omit<Extract<ChartTargetSelector, { kind: "tile" }>, "kind">>({
  group: true,
  item: true,
});
const SANKEY_LINK_INPUT_KEYS = keysOf<
  Omit<Extract<ChartTargetSelector, { kind: "sankeyLink" }>, "kind">
>({
  sourceId: true,
  targetId: true,
});
const DIAG_LABEL_INPUT_KEYS = keysOf<
  Omit<Extract<TargetSelector, { type: "diagramConnectorLabel" }>, "type" | "id">
>({
  connector: true,
  branch: true,
  label: true,
});

const MARK_BY_INDEX_KEYS = keysOf<Extract<ChartMarkSelector, { by: "markIndex" }>>({
  by: true,
  markIndex: true,
});
const MARK_BY_KIND_INDEX_KEYS = keysOf<Extract<ChartMarkSelector, { by: "kindIndex" }>>({
  by: true,
  kind: true,
  index: true,
});
const MARK_BY_KIND_KEYS = keysOf<Extract<ChartMarkSelector, { by: "kind" }>>({
  by: true,
  kind: true,
});
const MARK_BY_LABEL_KEYS = keysOf<Extract<ChartMarkSelector, { by: "label" }>>({
  by: true,
  label: true,
  kind: true,
});
const MARK_SHORTHAND_KIND_INDEX_KEYS = keysOf<
  Omit<Extract<ChartMarkSelector, { by: "kindIndex" }>, "by">
>({
  kind: true,
  index: true,
});
const MARK_SHORTHAND_KIND_KEYS = keysOf<Omit<Extract<ChartMarkSelector, { by: "kind" }>, "by">>({
  kind: true,
});
const MARK_SHORTHAND_LABEL_KEYS = keysOf<Omit<Extract<ChartMarkSelector, { by: "label" }>, "by">>({
  label: true,
  kind: true,
});

const SANKEY_NODE_BY_ID_KEYS = keysOf<Extract<SankeyNodeSelector, { by: "id" }>>({
  by: true,
  nodeId: true,
});
const SANKEY_NODE_BY_LABEL_KEYS = keysOf<Extract<SankeyNodeSelector, { by: "label" }>>({
  by: true,
  label: true,
});
const SANKEY_NODE_SHORTHAND_ID_KEYS = keysOf<Omit<Extract<SankeyNodeSelector, { by: "id" }>, "by">>(
  {
    nodeId: true,
  },
);
const SANKEY_NODE_SHORTHAND_LABEL_KEYS = keysOf<
  Omit<Extract<SankeyNodeSelector, { by: "label" }>, "by">
>({
  label: true,
});

const CONN_BY_INDEX_KEYS = keysOf<Extract<DiagramConnectorSelector, { by: "index" }>>({
  by: true,
  index: true,
});
const CONN_BY_EDGE_KEYS = keysOf<Extract<DiagramConnectorSelector, { by: "edge" }>>({
  by: true,
  fromAnchor: true,
  toAnchor: true,
});
const CONN_BY_BUS_KEYS = keysOf<Extract<DiagramConnectorSelector, { by: "bus" }>>({
  by: true,
  fromAnchor: true,
});
const CONN_SHORTHAND_EDGE_KEYS = keysOf<
  Omit<Extract<DiagramConnectorSelector, { by: "edge" }>, "by">
>({
  fromAnchor: true,
  toAnchor: true,
});
const CONN_SHORTHAND_BUS_KEYS = keysOf<
  Omit<Extract<DiagramConnectorSelector, { by: "bus" }>, "by">
>({
  fromAnchor: true,
});

const LABEL_BY_INDEX_KEYS = keysOf<Extract<DiagramLabelSelector, { by: "index" }>>({
  by: true,
  index: true,
});
const LABEL_BY_ELEMENT_ID_KEYS = keysOf<Extract<DiagramLabelSelector, { by: "elementId" }>>({
  by: true,
  elementId: true,
});
const LABEL_SHORTHAND_ELEMENT_ID_KEYS = keysOf<
  Omit<Extract<DiagramLabelSelector, { by: "elementId" }>, "by">
>({
  elementId: true,
});

// ---------------------------------------------------------------------------
// Primitive validation helpers (1:1 with Rust frame.rs & caption.rs bounds)
// ---------------------------------------------------------------------------

function fail(message: string, astPath?: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    astPath !== undefined && astPath.length > 0 ? `${message} at \`${astPath}\`` : message,
    astPath !== undefined && astPath.length > 0 ? { astPath } : undefined,
  );
}

function isControlCodePoint(cp: number): boolean {
  return cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f);
}

function hasForbiddenControlChar(
  text: string,
  mode: "strict" | "allowNewline" = "strict",
): boolean {
  for (const ch of text) {
    const cp = ch.codePointAt(0);
    if (cp === undefined) {
      continue;
    }
    if (mode === "allowNewline" && cp === 0x0a) {
      continue;
    }
    if (isControlCodePoint(cp)) {
      return true;
    }
  }
  return false;
}

function isValidHexColor(value: unknown): value is string {
  return typeof value === "string" && HEX_COLOR_RE.test(value);
}

function assertNonEmptyString(
  value: unknown,
  astPath: string,
  options?: { readonly allowWhitespaceOnly?: boolean; readonly allowNewline?: boolean },
): string {
  if (typeof value !== "string") {
    fail(`expected string, got ${formatUnknownValue(value)}`, astPath);
  }
  if (value.length === 0) {
    fail("must not be empty", astPath);
  }
  if (options?.allowWhitespaceOnly !== true && value.trim().length === 0) {
    fail("must not be whitespace-only", astPath);
  }
  if (hasForbiddenControlChar(value, options?.allowNewline === true ? "allowNewline" : "strict")) {
    fail("contains forbidden control character", astPath);
  }
  return value;
}

function assertSpokenString(value: unknown, astPath: string): string {
  if (typeof value !== "string") {
    fail(`expected string, got ${formatUnknownValue(value)}`, astPath);
  }
  for (const ch of value) {
    const cp = ch.codePointAt(0);
    if (cp === undefined) {
      continue;
    }
    if (cp === 0x09 || cp === 0x0a || cp === 0x0d) {
      continue;
    }
    if (isControlCodePoint(cp)) {
      fail("contains forbidden control character", astPath);
    }
  }
  return value;
}

function assertCaptionString(value: unknown, astPath: string): string {
  if (typeof value !== "string") {
    fail(`expected string, got ${formatUnknownValue(value)}`, astPath);
  }
  if (hasForbiddenControlChar(value, "allowNewline")) {
    fail("contains forbidden control character", astPath);
  }
  return value;
}

function assertEnumValue<T extends string>(
  value: unknown,
  allowed: ReadonlySet<T>,
  astPath: string,
): T {
  if (typeof value !== "string") {
    fail(`expected one of ${[...allowed].join(", ")}, got ${formatUnknownValue(value)}`, astPath);
  }
  for (const candidate of allowed) {
    if (candidate === value) {
      return candidate;
    }
  }
  return fail(`invalid value "${value}" (expected one of: ${[...allowed].join(", ")})`, astPath);
}

function assertHexColor(value: unknown, astPath: string): string {
  if (!isValidHexColor(value)) {
    fail(`invalid hex color ${formatUnknownValue(value)} (expected #RRGGBB or #RRGGBBAA)`, astPath);
  }
  return value;
}

function assertBoolean(value: unknown, astPath: string): boolean {
  if (typeof value !== "boolean") {
    fail(`expected boolean, got ${formatUnknownValue(value)}`, astPath);
  }
  return value;
}

function assertNonNegativeInteger(value: unknown, astPath: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) {
    fail(`expected non-negative integer, got ${formatUnknownValue(value)}`, astPath);
  }
  return normalizeZero(value);
}

function assertPositiveInteger(
  value: unknown,
  astPath: string,
  max = Number.MAX_SAFE_INTEGER,
): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 1 || value > max) {
    fail(`expected positive integer in [1, ${max}], got ${formatUnknownValue(value)}`, astPath);
  }
  return value;
}

function assertFiniteF32(value: unknown, astPath: string): number {
  if (typeof value !== "number") {
    fail(`expected finite number, got ${formatUnknownValue(value)}`, astPath);
  }
  return normalizeFiniteNumber(value, astPath);
}

function assertPositiveF32(value: unknown, astPath: string): number {
  const n = assertFiniteF32(value, astPath);
  if (n <= 0 || Math.fround(n) <= 0) {
    fail(`expected finite positive f32 number, got ${String(n)}`, astPath);
  }
  return n;
}

function assertNonNegativeF32(value: unknown, astPath: string): number {
  const n = assertFiniteF32(value, astPath);
  if (n < 0) {
    fail(`expected non-negative number, got ${String(n)}`, astPath);
  }
  return n;
}

function assertRangeF32(
  value: unknown,
  min: number,
  max: number,
  options: { readonly minExclusive?: boolean; readonly maxExclusive?: boolean },
  astPath: string,
): number {
  const n = assertFiniteF32(value, astPath);
  const f = Math.fround(n);
  const lowBad = options.minExclusive === true ? n <= min || f <= min : n < min || f < min;
  const highBad = options.maxExclusive === true ? n >= max || f >= max : n > max || f > max;
  if (lowBad || highBad) {
    const lb = options.minExclusive === true ? "(" : "[";
    const rb = options.maxExclusive === true ? ")" : "]";
    fail(`expected number in ${lb}${min}, ${max}${rb}, got ${String(n)}`, astPath);
  }
  return n;
}

function assertIndexOrName(value: unknown, astPath: string): IndexOrName {
  if (typeof value === "number") {
    return assertNonNegativeInteger(value, astPath);
  }
  if (typeof value === "string") {
    return assertNonEmptyString(value, astPath, { allowWhitespaceOnly: true });
  }
  return fail(`expected non-negative integer or string, got ${formatUnknownValue(value)}`, astPath);
}

function assertDenseArray(value: unknown, astPath: string): readonly unknown[] {
  assertArrayInput(value, astPath);
  for (let i = 0; i < value.length; i += 1) {
    if (!Object.hasOwn(value, i)) {
      fail("sparse array holes are not allowed", `${astPath}[${i}]`);
    }
  }
  return value;
}

function deepFreeze<T>(value: T): T {
  if (typeof value !== "object" || value === null || Object.isFrozen(value)) {
    return value;
  }
  if (Array.isArray(value)) {
    for (const item of value) {
      deepFreeze(item);
    }
    return Object.freeze(value);
  }
  for (const key of Object.keys(value)) {
    deepFreeze(Reflect.get(value, key));
  }
  return Object.freeze(value);
}

// ---------------------------------------------------------------------------
// Normalizers for selector sub-specs
// ---------------------------------------------------------------------------

function normalizeSankeyNodeSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): SankeyNodeSelector {
  if (typeof raw === "string") {
    return { by: "id", nodeId: assertNonEmptyString(raw, astPath) };
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const by = getOwnProperty(raw, "by");
    if (by !== undefined) {
      if (by === "id") {
        assertAllowedKeys(raw, SANKEY_NODE_BY_ID_KEYS, "SankeyNodeSelector", astPath);
        return {
          by: "id",
          nodeId: assertNonEmptyString(
            getOwnProperty(raw, "nodeId"),
            joinAstPath(astPath, "nodeId"),
          ),
        };
      }
      if (by === "label") {
        assertAllowedKeys(raw, SANKEY_NODE_BY_LABEL_KEYS, "SankeyNodeSelector", astPath);
        return {
          by: "label",
          label: assertNonEmptyString(getOwnProperty(raw, "label"), joinAstPath(astPath, "label"), {
            allowWhitespaceOnly: true,
          }),
        };
      }
      fail(
        `invalid SankeyNodeSelector.by ${formatUnknownValue(by)} (expected "id" or "label")`,
        joinAstPath(astPath, "by"),
      );
    }
    const hasNodeId = Object.hasOwn(raw, "nodeId");
    const hasLabel = Object.hasOwn(raw, "label");
    if (hasNodeId && !hasLabel) {
      assertAllowedKeys(raw, SANKEY_NODE_SHORTHAND_ID_KEYS, "SankeyNodeSelector", astPath);
      return {
        by: "id",
        nodeId: assertNonEmptyString(getOwnProperty(raw, "nodeId"), joinAstPath(astPath, "nodeId")),
      };
    }
    if (hasLabel && !hasNodeId) {
      assertAllowedKeys(raw, SANKEY_NODE_SHORTHAND_LABEL_KEYS, "SankeyNodeSelector", astPath);
      return {
        by: "label",
        label: assertNonEmptyString(getOwnProperty(raw, "label"), joinAstPath(astPath, "label"), {
          allowWhitespaceOnly: true,
        }),
      };
    }
    return fail('SankeyNodeSelector must specify exactly one of "nodeId" or "label"', astPath);
  });
}

function normalizeChartMarkSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): ChartMarkSelector {
  if (typeof raw === "number") {
    return { by: "markIndex", markIndex: assertNonNegativeInteger(raw, astPath) };
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const by = getOwnProperty(raw, "by");
    if (by !== undefined) {
      if (by === "markIndex") {
        assertAllowedKeys(raw, MARK_BY_INDEX_KEYS, "ChartMarkSelector", astPath);
        return {
          by: "markIndex",
          markIndex: assertNonNegativeInteger(
            getOwnProperty(raw, "markIndex"),
            joinAstPath(astPath, "markIndex"),
          ),
        };
      }
      if (by === "kindIndex") {
        assertAllowedKeys(raw, MARK_BY_KIND_INDEX_KEYS, "ChartMarkSelector", astPath);
        return {
          by: "kindIndex",
          kind: assertEnumValue(
            getOwnProperty(raw, "kind"),
            CHART_MARK_KINDS,
            joinAstPath(astPath, "kind"),
          ),
          index: assertNonNegativeInteger(
            getOwnProperty(raw, "index"),
            joinAstPath(astPath, "index"),
          ),
        };
      }
      if (by === "kind") {
        assertAllowedKeys(raw, MARK_BY_KIND_KEYS, "ChartMarkSelector", astPath);
        return {
          by: "kind",
          kind: assertEnumValue(
            getOwnProperty(raw, "kind"),
            CHART_MARK_KINDS,
            joinAstPath(astPath, "kind"),
          ),
        };
      }
      if (by === "label") {
        assertAllowedKeys(raw, MARK_BY_LABEL_KEYS, "ChartMarkSelector", astPath);
        const label = assertNonEmptyString(
          getOwnProperty(raw, "label"),
          joinAstPath(astPath, "label"),
          { allowWhitespaceOnly: true },
        );
        const rawKind = getOwnProperty(raw, "kind");
        if (rawKind !== undefined) {
          return {
            by: "label",
            label,
            kind: assertEnumValue(rawKind, CHART_MARK_KINDS, joinAstPath(astPath, "kind")),
          };
        }
        return { by: "label", label };
      }
      fail(`invalid ChartMarkSelector.by ${formatUnknownValue(by)}`, joinAstPath(astPath, "by"));
    }

    const hasLabel = Object.hasOwn(raw, "label");
    const hasIndex = Object.hasOwn(raw, "index");
    const hasKind = Object.hasOwn(raw, "kind");
    if (hasLabel) {
      assertAllowedKeys(raw, MARK_SHORTHAND_LABEL_KEYS, "ChartMarkSelector", astPath);
      const label = assertNonEmptyString(
        getOwnProperty(raw, "label"),
        joinAstPath(astPath, "label"),
        { allowWhitespaceOnly: true },
      );
      const rawKind = getOwnProperty(raw, "kind");
      if (rawKind !== undefined) {
        return {
          by: "label",
          label,
          kind: assertEnumValue(rawKind, CHART_MARK_KINDS, joinAstPath(astPath, "kind")),
        };
      }
      return { by: "label", label };
    }
    if (hasKind && hasIndex) {
      assertAllowedKeys(raw, MARK_SHORTHAND_KIND_INDEX_KEYS, "ChartMarkSelector", astPath);
      return {
        by: "kindIndex",
        kind: assertEnumValue(
          getOwnProperty(raw, "kind"),
          CHART_MARK_KINDS,
          joinAstPath(astPath, "kind"),
        ),
        index: assertNonNegativeInteger(
          getOwnProperty(raw, "index"),
          joinAstPath(astPath, "index"),
        ),
      };
    }
    if (hasKind) {
      assertAllowedKeys(raw, MARK_SHORTHAND_KIND_KEYS, "ChartMarkSelector", astPath);
      return {
        by: "kind",
        kind: assertEnumValue(
          getOwnProperty(raw, "kind"),
          CHART_MARK_KINDS,
          joinAstPath(astPath, "kind"),
        ),
      };
    }
    return fail("ChartMarkSelector must specify markIndex, kind, kind+index, or label", astPath);
  });
}

function normalizeDiagramConnectorSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): DiagramConnectorSelector {
  if (typeof raw === "number") {
    return { by: "index", index: assertNonNegativeInteger(raw, astPath) };
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const by = getOwnProperty(raw, "by");
    if (by !== undefined) {
      if (by === "index") {
        assertAllowedKeys(raw, CONN_BY_INDEX_KEYS, "DiagramConnectorSelector", astPath);
        return {
          by: "index",
          index: assertNonNegativeInteger(
            getOwnProperty(raw, "index"),
            joinAstPath(astPath, "index"),
          ),
        };
      }
      if (by === "edge") {
        assertAllowedKeys(raw, CONN_BY_EDGE_KEYS, "DiagramConnectorSelector", astPath);
        return {
          by: "edge",
          fromAnchor: assertNonEmptyString(
            getOwnProperty(raw, "fromAnchor"),
            joinAstPath(astPath, "fromAnchor"),
          ),
          toAnchor: assertNonEmptyString(
            getOwnProperty(raw, "toAnchor"),
            joinAstPath(astPath, "toAnchor"),
          ),
        };
      }
      if (by === "bus") {
        assertAllowedKeys(raw, CONN_BY_BUS_KEYS, "DiagramConnectorSelector", astPath);
        return {
          by: "bus",
          fromAnchor: assertNonEmptyString(
            getOwnProperty(raw, "fromAnchor"),
            joinAstPath(astPath, "fromAnchor"),
          ),
        };
      }
      fail(
        `invalid DiagramConnectorSelector.by ${formatUnknownValue(by)}`,
        joinAstPath(astPath, "by"),
      );
    }

    const hasFrom = Object.hasOwn(raw, "fromAnchor");
    const hasTo = Object.hasOwn(raw, "toAnchor");
    if (hasFrom && hasTo) {
      assertAllowedKeys(raw, CONN_SHORTHAND_EDGE_KEYS, "DiagramConnectorSelector", astPath);
      return {
        by: "edge",
        fromAnchor: assertNonEmptyString(
          getOwnProperty(raw, "fromAnchor"),
          joinAstPath(astPath, "fromAnchor"),
        ),
        toAnchor: assertNonEmptyString(
          getOwnProperty(raw, "toAnchor"),
          joinAstPath(astPath, "toAnchor"),
        ),
      };
    }
    if (hasFrom) {
      assertAllowedKeys(raw, CONN_SHORTHAND_BUS_KEYS, "DiagramConnectorSelector", astPath);
      return {
        by: "bus",
        fromAnchor: assertNonEmptyString(
          getOwnProperty(raw, "fromAnchor"),
          joinAstPath(astPath, "fromAnchor"),
        ),
      };
    }
    return fail(
      "DiagramConnectorSelector must specify index, { fromAnchor, toAnchor }, or { fromAnchor }",
      astPath,
    );
  });
}

function normalizeDiagramLabelSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): DiagramLabelSelector {
  if (typeof raw === "number") {
    return { by: "index", index: assertNonNegativeInteger(raw, astPath) };
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const by = getOwnProperty(raw, "by");
    if (by !== undefined) {
      if (by === "index") {
        assertAllowedKeys(raw, LABEL_BY_INDEX_KEYS, "DiagramLabelSelector", astPath);
        return {
          by: "index",
          index: assertNonNegativeInteger(
            getOwnProperty(raw, "index"),
            joinAstPath(astPath, "index"),
          ),
        };
      }
      if (by === "elementId") {
        assertAllowedKeys(raw, LABEL_BY_ELEMENT_ID_KEYS, "DiagramLabelSelector", astPath);
        return {
          by: "elementId",
          elementId: assertNonEmptyString(
            getOwnProperty(raw, "elementId"),
            joinAstPath(astPath, "elementId"),
          ),
        };
      }
      fail(`invalid DiagramLabelSelector.by ${formatUnknownValue(by)}`, joinAstPath(astPath, "by"));
    }
    assertAllowedKeys(raw, LABEL_SHORTHAND_ELEMENT_ID_KEYS, "DiagramLabelSelector", astPath);
    return {
      by: "elementId",
      elementId: assertNonEmptyString(
        getOwnProperty(raw, "elementId"),
        joinAstPath(astPath, "elementId"),
      ),
    };
  });
}

function normalizeChartTargetSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): ChartTargetSelector {
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const kind = getOwnProperty(raw, "kind");
    switch (kind) {
      case "bar":
        assertAllowedKeys(raw, CHART_BAR_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "bar",
          category: assertIndexOrName(
            getOwnProperty(raw, "category"),
            joinAstPath(astPath, "category"),
          ),
        };
      case "groupedBar":
        assertAllowedKeys(raw, CHART_GROUPED_BAR_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "groupedBar",
          category: assertIndexOrName(
            getOwnProperty(raw, "category"),
            joinAstPath(astPath, "category"),
          ),
          series: assertIndexOrName(getOwnProperty(raw, "series"), joinAstPath(astPath, "series")),
        };
      case "stackedSegment":
        assertAllowedKeys(raw, CHART_STACKED_SEGMENT_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "stackedSegment",
          category: assertIndexOrName(
            getOwnProperty(raw, "category"),
            joinAstPath(astPath, "category"),
          ),
          series: assertIndexOrName(getOwnProperty(raw, "series"), joinAstPath(astPath, "series")),
        };
      case "stackCategory":
        assertAllowedKeys(raw, CHART_STACK_CATEGORY_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "stackCategory",
          category: assertIndexOrName(
            getOwnProperty(raw, "category"),
            joinAstPath(astPath, "category"),
          ),
        };
      case "bridgeStep":
        assertAllowedKeys(raw, CHART_BRIDGE_STEP_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "bridgeStep",
          step: assertIndexOrName(getOwnProperty(raw, "step"), joinAstPath(astPath, "step")),
        };
      case "series":
        assertAllowedKeys(raw, CHART_SERIES_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "series",
          series: assertIndexOrName(getOwnProperty(raw, "series"), joinAstPath(astPath, "series")),
        };
      case "range":
        assertAllowedKeys(raw, CHART_RANGE_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "range",
          range: assertIndexOrName(getOwnProperty(raw, "range"), joinAstPath(astPath, "range")),
        };
      case "xyPoint":
        assertAllowedKeys(raw, CHART_XY_POINT_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "xyPoint",
          series: assertIndexOrName(getOwnProperty(raw, "series"), joinAstPath(astPath, "series")),
          point: assertIndexOrName(getOwnProperty(raw, "point"), joinAstPath(astPath, "point")),
        };
      case "slice":
        assertAllowedKeys(raw, CHART_SLICE_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "slice",
          slice: assertIndexOrName(getOwnProperty(raw, "slice"), joinAstPath(astPath, "slice")),
        };
      case "donutCenter":
        assertAllowedKeys(raw, CHART_DONUT_CENTER_KEYS, "ChartTargetSelector", astPath);
        return { kind: "donutCenter" };
      case "tile": {
        assertAllowedKeys(raw, CHART_TILE_KEYS, "ChartTargetSelector", astPath);
        const rawGroup = getOwnProperty(raw, "group");
        const item = assertIndexOrName(getOwnProperty(raw, "item"), joinAstPath(astPath, "item"));
        return rawGroup !== undefined
          ? {
              kind: "tile",
              group: assertIndexOrName(rawGroup, joinAstPath(astPath, "group")),
              item,
            }
          : { kind: "tile", item };
      }
      case "treemapGroup":
        assertAllowedKeys(raw, CHART_TREEMAP_GROUP_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "treemapGroup",
          group: assertIndexOrName(getOwnProperty(raw, "group"), joinAstPath(astPath, "group")),
        };
      case "sankeyStage":
        assertAllowedKeys(raw, CHART_SANKEY_STAGE_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "sankeyStage",
          stage: assertIndexOrName(getOwnProperty(raw, "stage"), joinAstPath(astPath, "stage")),
        };
      case "sankeyNode":
        assertAllowedKeys(raw, CHART_SANKEY_NODE_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "sankeyNode",
          node: normalizeSankeyNodeSelector(
            getOwnProperty(raw, "node"),
            joinAstPath(astPath, "node"),
            seen,
          ),
        };
      case "sankeyLink":
        assertAllowedKeys(raw, CHART_SANKEY_LINK_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "sankeyLink",
          sourceId: assertNonEmptyString(
            getOwnProperty(raw, "sourceId"),
            joinAstPath(astPath, "sourceId"),
          ),
          targetId: assertNonEmptyString(
            getOwnProperty(raw, "targetId"),
            joinAstPath(astPath, "targetId"),
          ),
        };
      case "mark":
        assertAllowedKeys(raw, CHART_MARK_KEYS, "ChartTargetSelector", astPath);
        return {
          kind: "mark",
          mark: normalizeChartMarkSelector(
            getOwnProperty(raw, "mark"),
            joinAstPath(astPath, "mark"),
            seen,
          ),
        };
      default:
        return fail(
          `invalid ChartTargetSelector.kind ${formatUnknownValue(kind)}`,
          joinAstPath(astPath, "kind"),
        );
    }
  });
}

function normalizeTargetSelector(
  raw: unknown,
  astPath = "target",
  seen: Set<object> = new Set(),
): TargetSelector {
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const type = getOwnProperty(raw, "type");
    switch (type) {
      case "node":
        assertAllowedKeys(raw, TARGET_NODE_KEYS, "TargetSelector", astPath);
        return {
          type: "node",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
        };
      case "chartRole":
        assertAllowedKeys(raw, TARGET_CHART_ROLE_KEYS, "TargetSelector", astPath);
        return {
          type: "chartRole",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          role: assertEnumValue(
            getOwnProperty(raw, "role"),
            CHART_ROLES,
            joinAstPath(astPath, "role"),
          ),
        };
      case "chart": {
        assertAllowedKeys(raw, TARGET_CHART_KEYS, "TargetSelector", astPath);
        const id = assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id"));
        const target = normalizeChartTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawPart = getOwnProperty(raw, "part");
        return rawPart !== undefined
          ? {
              type: "chart",
              id,
              target,
              part: assertEnumValue(rawPart, CHART_PARTS, joinAstPath(astPath, "part")),
            }
          : { type: "chart", id, target };
      }
      case "tableHeaderRow":
        assertAllowedKeys(raw, TARGET_TABLE_HEADER_ROW_KEYS, "TargetSelector", astPath);
        return {
          type: "tableHeaderRow",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          row: assertIndexOrName(getOwnProperty(raw, "row"), joinAstPath(astPath, "row")),
        };
      case "tableBodyRow":
        assertAllowedKeys(raw, TARGET_TABLE_BODY_ROW_KEYS, "TargetSelector", astPath);
        return {
          type: "tableBodyRow",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          row: assertIndexOrName(getOwnProperty(raw, "row"), joinAstPath(astPath, "row")),
        };
      case "tableColumn":
        assertAllowedKeys(raw, TARGET_TABLE_COL_KEYS, "TargetSelector", astPath);
        return {
          type: "tableColumn",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          column: assertIndexOrName(getOwnProperty(raw, "column"), joinAstPath(astPath, "column")),
        };
      case "listItem":
        assertAllowedKeys(raw, TARGET_LIST_ITEM_KEYS, "TargetSelector", astPath);
        return {
          type: "listItem",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          item: assertIndexOrName(getOwnProperty(raw, "item"), joinAstPath(astPath, "item")),
        };
      case "diagramConnector":
        assertAllowedKeys(raw, TARGET_DIAG_CONN_KEYS, "TargetSelector", astPath);
        return {
          type: "diagramConnector",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          connector: normalizeDiagramConnectorSelector(
            getOwnProperty(raw, "connector"),
            joinAstPath(astPath, "connector"),
            seen,
          ),
        };
      case "diagramBusBranch":
        assertAllowedKeys(raw, TARGET_DIAG_BRANCH_KEYS, "TargetSelector", astPath);
        return {
          type: "diagramBusBranch",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          connector: normalizeDiagramConnectorSelector(
            getOwnProperty(raw, "connector"),
            joinAstPath(astPath, "connector"),
            seen,
          ),
          branch: assertIndexOrName(getOwnProperty(raw, "branch"), joinAstPath(astPath, "branch")),
        };
      case "diagramConnectorLabel": {
        assertAllowedKeys(raw, TARGET_DIAG_LABEL_KEYS, "TargetSelector", astPath);
        const id = assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id"));
        const connector = normalizeDiagramConnectorSelector(
          getOwnProperty(raw, "connector"),
          joinAstPath(astPath, "connector"),
          seen,
        );
        const rawBranch = getOwnProperty(raw, "branch");
        const label = normalizeDiagramLabelSelector(
          getOwnProperty(raw, "label"),
          joinAstPath(astPath, "label"),
          seen,
        );
        return rawBranch !== undefined
          ? {
              type: "diagramConnectorLabel",
              id,
              connector,
              branch: assertIndexOrName(rawBranch, joinAstPath(astPath, "branch")),
              label,
            }
          : { type: "diagramConnectorLabel", id, connector, label };
      }
      default:
        return fail(
          `invalid TargetSelector.type ${formatUnknownValue(type)}`,
          joinAstPath(astPath, "type"),
        );
    }
  });
}

// ---------------------------------------------------------------------------
// Normalizers for Voice, CaptionStyle, Defaults, Transition, Action, Beat, Scene, Storyboard
// ---------------------------------------------------------------------------

function normalizeSafeZoneRect(raw: unknown, astPath: string, seen: Set<object>): SafeZoneRect {
  assertObjectWithKeys(raw, SAFE_ZONE_RECT_KEYS, "SafeZoneRect", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const x = assertRangeF32(
      getOwnProperty(raw, "x"),
      0,
      1,
      { maxExclusive: true },
      joinAstPath(astPath, "x"),
    );
    const y = assertRangeF32(
      getOwnProperty(raw, "y"),
      0,
      1,
      { maxExclusive: true },
      joinAstPath(astPath, "y"),
    );
    const width = assertRangeF32(
      getOwnProperty(raw, "width"),
      0,
      1,
      { minExclusive: true },
      joinAstPath(astPath, "width"),
    );
    const height = assertRangeF32(
      getOwnProperty(raw, "height"),
      0,
      1,
      { minExclusive: true },
      joinAstPath(astPath, "height"),
    );
    if (x + width > 1.0 || Math.fround(x) + Math.fround(width) > 1.0) {
      fail(`safeZone.x + safeZone.width (${x} + ${width}) exceeds 1.0`, astPath);
    }
    if (y + height > 1.0 || Math.fround(y) + Math.fround(height) > 1.0) {
      fail(`safeZone.y + safeZone.height (${y} + ${height}) exceeds 1.0`, astPath);
    }
    return { x, y, width, height };
  });
}

function normalizeCaptionStyle(
  raw: unknown,
  astPath: string,
  seen: Set<object> = new Set(),
): CaptionStyle {
  assertObjectWithKeys(raw, CAPTION_STYLE_KEYS, "CaptionStyle", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawFamilies = getOwnProperty(raw, "fontFamilies");
    let fontFamilies: readonly string[] | undefined;
    if (rawFamilies !== undefined) {
      const famPath = joinAstPath(astPath, "fontFamilies");
      const arr = assertDenseArray(rawFamilies, famPath);
      if (arr.length === 0) {
        fail("fontFamilies must not be empty", famPath);
      }
      const families: string[] = [];
      for (let i = 0; i < arr.length; i += 1) {
        families.push(assertNonEmptyString(arr[i], `${famPath}[${i}]`));
      }
      fontFamilies = families;
    }
    const rawFontSize = getOwnProperty(raw, "fontSize");
    const fontSize =
      rawFontSize !== undefined
        ? assertPositiveF32(rawFontSize, joinAstPath(astPath, "fontSize"))
        : undefined;
    const rawFontWeight = getOwnProperty(raw, "fontWeight");
    const fontWeight =
      rawFontWeight !== undefined
        ? assertPositiveInteger(rawFontWeight, joinAstPath(astPath, "fontWeight"), 1000)
        : undefined;
    const rawItalic = getOwnProperty(raw, "italic");
    const italic =
      rawItalic !== undefined
        ? assertBoolean(rawItalic, joinAstPath(astPath, "italic"))
        : undefined;
    const rawLeading = getOwnProperty(raw, "leading");
    const leading =
      rawLeading !== undefined
        ? assertPositiveF32(rawLeading, joinAstPath(astPath, "leading"))
        : undefined;
    const rawTextColor = getOwnProperty(raw, "textColor");
    const textColor =
      rawTextColor !== undefined
        ? assertHexColor(rawTextColor, joinAstPath(astPath, "textColor"))
        : undefined;
    const rawBgColor = getOwnProperty(raw, "backgroundColor");
    const backgroundColor =
      rawBgColor !== undefined
        ? assertHexColor(rawBgColor, joinAstPath(astPath, "backgroundColor"))
        : undefined;
    const rawBorderColor = getOwnProperty(raw, "borderColor");
    const borderColor =
      rawBorderColor !== undefined
        ? assertHexColor(rawBorderColor, joinAstPath(astPath, "borderColor"))
        : undefined;
    const rawAlign = getOwnProperty(raw, "align");
    const align =
      rawAlign !== undefined
        ? assertEnumValue(rawAlign, TEXT_ALIGNS, joinAstPath(astPath, "align"))
        : undefined;
    const rawRatio = getOwnProperty(raw, "barHeightRatio");
    const barHeightRatio =
      rawRatio !== undefined
        ? assertRangeF32(
            rawRatio,
            0,
            0.5,
            { minExclusive: true },
            joinAstPath(astPath, "barHeightRatio"),
          )
        : undefined;
    const rawSafeZone = getOwnProperty(raw, "safeZone");
    const safeZone =
      rawSafeZone !== undefined
        ? normalizeSafeZoneRect(rawSafeZone, joinAstPath(astPath, "safeZone"), seen)
        : undefined;

    return {
      ...(fontFamilies !== undefined ? { fontFamilies } : {}),
      ...(fontSize !== undefined ? { fontSize } : {}),
      ...(fontWeight !== undefined ? { fontWeight } : {}),
      ...(italic !== undefined ? { italic } : {}),
      ...(leading !== undefined ? { leading } : {}),
      ...(textColor !== undefined ? { textColor } : {}),
      ...(backgroundColor !== undefined ? { backgroundColor } : {}),
      ...(borderColor !== undefined ? { borderColor } : {}),
      ...(align !== undefined ? { align } : {}),
      ...(barHeightRatio !== undefined ? { barHeightRatio } : {}),
      ...(safeZone !== undefined ? { safeZone } : {}),
    };
  });
}

/**
 * Normalizes and validates a `VoiceSpec` object (strict own-key checks, finite f32 speed bounds,
 * cycle protection, and control-character hygiene).
 *
 * Shared internally by `normalizeStoryboardSpec` and host voice adapters. Not re-exported from
 * public barrels.
 *
 * @internal
 */
export function normalizeVoiceSpec(
  raw: unknown,
  astPath = "voice",
  seen: Set<object> = new Set(),
): VoiceSpec {
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const provider = getOwnProperty(raw, "provider");
    switch (provider) {
      case "gemini": {
        assertAllowedKeys(raw, VOICE_GEMINI_KEYS, "VoiceSpec", astPath);
        const voiceId = assertNonEmptyString(
          getOwnProperty(raw, "voiceId"),
          joinAstPath(astPath, "voiceId"),
        );
        const rawModel = getOwnProperty(raw, "model");
        const rawSpeed = getOwnProperty(raw, "speed");
        const rawStyle = getOwnProperty(raw, "style");
        const rawLang = getOwnProperty(raw, "languageCode");
        return {
          provider: "gemini",
          voiceId,
          ...(rawModel !== undefined
            ? { model: assertNonEmptyString(rawModel, joinAstPath(astPath, "model")) }
            : {}),
          ...(rawSpeed !== undefined
            ? {
                speed: assertRangeF32(
                  rawSpeed,
                  MIN_VOICE_SPEED,
                  MAX_VOICE_SPEED,
                  {},
                  joinAstPath(astPath, "speed"),
                ),
              }
            : {}),
          ...(rawStyle !== undefined
            ? { style: assertSpokenString(rawStyle, joinAstPath(astPath, "style")) }
            : {}),
          ...(rawLang !== undefined
            ? {
                languageCode: assertNonEmptyString(rawLang, joinAstPath(astPath, "languageCode")),
              }
            : {}),
        };
      }
      case "elevenlabs": {
        assertAllowedKeys(raw, VOICE_ELEVENLABS_KEYS, "VoiceSpec", astPath);
        const voiceId = assertNonEmptyString(
          getOwnProperty(raw, "voiceId"),
          joinAstPath(astPath, "voiceId"),
        );
        const rawModel = getOwnProperty(raw, "model");
        const rawSpeed = getOwnProperty(raw, "speed");
        const rawContinuity = getOwnProperty(raw, "continuity");
        return {
          provider: "elevenlabs",
          voiceId,
          ...(rawModel !== undefined
            ? { model: assertNonEmptyString(rawModel, joinAstPath(astPath, "model")) }
            : {}),
          ...(rawSpeed !== undefined
            ? {
                speed: assertRangeF32(
                  rawSpeed,
                  MIN_VOICE_SPEED,
                  MAX_VOICE_SPEED,
                  {},
                  joinAstPath(astPath, "speed"),
                ),
              }
            : {}),
          ...(rawContinuity !== undefined
            ? { continuity: assertBoolean(rawContinuity, joinAstPath(astPath, "continuity")) }
            : {}),
        };
      }
      case "openai": {
        assertAllowedKeys(raw, VOICE_OPENAI_KEYS, "VoiceSpec", astPath);
        const voiceId = assertNonEmptyString(
          getOwnProperty(raw, "voiceId"),
          joinAstPath(astPath, "voiceId"),
        );
        const rawModel = getOwnProperty(raw, "model");
        const rawSpeed = getOwnProperty(raw, "speed");
        const rawBaseUrl = getOwnProperty(raw, "baseUrl");
        const rawInstructions = getOwnProperty(raw, "instructions");
        return {
          provider: "openai",
          voiceId,
          ...(rawModel !== undefined
            ? { model: assertNonEmptyString(rawModel, joinAstPath(astPath, "model")) }
            : {}),
          ...(rawSpeed !== undefined
            ? {
                speed: assertRangeF32(
                  rawSpeed,
                  MIN_VOICE_SPEED,
                  MAX_VOICE_SPEED,
                  {},
                  joinAstPath(astPath, "speed"),
                ),
              }
            : {}),
          ...(rawBaseUrl !== undefined
            ? { baseUrl: assertNonEmptyString(rawBaseUrl, joinAstPath(astPath, "baseUrl")) }
            : {}),
          ...(rawInstructions !== undefined
            ? {
                instructions: assertSpokenString(
                  rawInstructions,
                  joinAstPath(astPath, "instructions"),
                ),
              }
            : {}),
        };
      }
      case "prerecorded": {
        assertAllowedKeys(raw, VOICE_PRERECORDED_KEYS, "VoiceSpec", astPath);
        const rawBaseDir = getOwnProperty(raw, "baseDir");
        return {
          provider: "prerecorded",
          ...(rawBaseDir !== undefined
            ? { baseDir: assertNonEmptyString(rawBaseDir, joinAstPath(astPath, "baseDir")) }
            : {}),
        };
      }
      default:
        return fail(
          `invalid VoiceSpec.provider ${formatUnknownValue(provider)}`,
          joinAstPath(astPath, "provider"),
        );
    }
  });
}

function normalizePronunciations(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): Readonly<Record<string, string>> {
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const out: Record<string, string> = {};
    for (const key of Object.keys(raw)) {
      const entryPath = formatMapKey(astPath, key);
      if (key.length === 0) {
        fail("pronunciations key must not be empty", entryPath);
      }
      const val = getOwnProperty(raw, key);
      if (typeof val !== "string") {
        fail(`expected string value, got ${formatUnknownValue(val)}`, entryPath);
      }
      assertSpokenString(val, entryPath);
      defineDataProperty(out, key, val);
    }
    return out;
  });
}

function normalizeStoryboardCaptions(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): StoryboardCaptionsSpec {
  assertObjectWithKeys(raw, STORYBOARD_CAPTIONS_KEYS, "StoryboardCaptionsSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawMode = getOwnProperty(raw, "mode");
    const rawStyle = getOwnProperty(raw, "style");
    const rawMaxLines = getOwnProperty(raw, "maxLines");
    return {
      ...(rawMode !== undefined
        ? {
            mode: assertEnumValue(rawMode, STORYBOARD_CAPTION_MODES, joinAstPath(astPath, "mode")),
          }
        : {}),
      ...(rawStyle !== undefined
        ? { style: normalizeCaptionStyle(rawStyle, joinAstPath(astPath, "style"), seen) }
        : {}),
      ...(rawMaxLines !== undefined
        ? {
            maxLines: assertPositiveInteger(
              rawMaxLines,
              joinAstPath(astPath, "maxLines"),
              0xffff_ffff,
            ),
          }
        : {}),
    };
  });
}

function normalizeSceneCaptions(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): SceneCaptionsSpec {
  assertObjectWithKeys(raw, SCENE_CAPTIONS_KEYS, "SceneCaptionsSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawMode = getOwnProperty(raw, "mode");
    const rawStyle = getOwnProperty(raw, "style");
    return {
      ...(rawMode !== undefined
        ? {
            mode: assertEnumValue(rawMode, STORYBOARD_CAPTION_MODES, joinAstPath(astPath, "mode")),
          }
        : {}),
      ...(rawStyle !== undefined
        ? { style: normalizeCaptionStyle(rawStyle, joinAstPath(astPath, "style"), seen) }
        : {}),
    };
  });
}

function normalizeStoryboardDefaults(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): StoryboardDefaultsSpec {
  assertObjectWithKeys(raw, STORYBOARD_DEFAULTS_KEYS, "StoryboardDefaultsSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawBeatPause = getOwnProperty(raw, "beatPauseSec");
    const rawSceneEndPause = getOwnProperty(raw, "sceneEndPauseSec");
    const rawTransitionDur = getOwnProperty(raw, "transitionDurationSec");
    const rawDimOpacity = getOwnProperty(raw, "dimOpacity");
    const rawReleaseDur = getOwnProperty(raw, "releaseDurationSec");
    const rawEmphasisColor = getOwnProperty(raw, "emphasisColor");
    return {
      ...(rawBeatPause !== undefined
        ? {
            beatPauseSec: assertNonNegativeF32(rawBeatPause, joinAstPath(astPath, "beatPauseSec")),
          }
        : {}),
      ...(rawSceneEndPause !== undefined
        ? {
            sceneEndPauseSec: assertNonNegativeF32(
              rawSceneEndPause,
              joinAstPath(astPath, "sceneEndPauseSec"),
            ),
          }
        : {}),
      ...(rawTransitionDur !== undefined
        ? {
            transitionDurationSec: assertPositiveF32(
              rawTransitionDur,
              joinAstPath(astPath, "transitionDurationSec"),
            ),
          }
        : {}),
      ...(rawDimOpacity !== undefined
        ? {
            dimOpacity: assertRangeF32(
              rawDimOpacity,
              0,
              1,
              { maxExclusive: true },
              joinAstPath(astPath, "dimOpacity"),
            ),
          }
        : {}),
      ...(rawReleaseDur !== undefined
        ? {
            releaseDurationSec: assertPositiveF32(
              rawReleaseDur,
              joinAstPath(astPath, "releaseDurationSec"),
            ),
          }
        : {}),
      ...(rawEmphasisColor !== undefined
        ? {
            emphasisColor: assertHexColor(rawEmphasisColor, joinAstPath(astPath, "emphasisColor")),
          }
        : {}),
    };
  });
}

function normalizeTransition(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): SceneTransitionSpec {
  if (raw === "cut") {
    return { type: "cut" };
  }
  if (raw === "fade") {
    return { type: "fade" };
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const type = getOwnProperty(raw, "type");
    switch (type) {
      case "cut":
        assertAllowedKeys(raw, TRANSITION_CUT_KEYS, "SceneTransitionSpec", astPath);
        return { type: "cut" };
      case "fade": {
        assertAllowedKeys(raw, TRANSITION_FADE_KEYS, "SceneTransitionSpec", astPath);
        const rawDur = getOwnProperty(raw, "durationSec");
        return rawDur !== undefined
          ? {
              type: "fade",
              durationSec: assertPositiveF32(rawDur, joinAstPath(astPath, "durationSec")),
            }
          : { type: "fade" };
      }
      case "slide": {
        assertAllowedKeys(raw, TRANSITION_SLIDE_KEYS, "SceneTransitionSpec", astPath);
        const direction = assertEnumValue(
          getOwnProperty(raw, "direction"),
          SLIDE_DIRECTIONS,
          joinAstPath(astPath, "direction"),
        );
        const rawDur = getOwnProperty(raw, "durationSec");
        return rawDur !== undefined
          ? {
              type: "slide",
              direction,
              durationSec: assertPositiveF32(rawDur, joinAstPath(astPath, "durationSec")),
            }
          : { type: "slide", direction };
      }
      default:
        return fail(
          `invalid SceneTransitionSpec.type ${formatUnknownValue(type)}`,
          joinAstPath(astPath, "type"),
        );
    }
  });
}

function normalizeTextCursor(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): boolean | TextCursor {
  if (typeof raw === "boolean") {
    return raw;
  }
  assertObjectWithKeys(raw, TEXT_CURSOR_KEYS, "TextCursor", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawWidth = getOwnProperty(raw, "width");
    const rawColor = getOwnProperty(raw, "color");
    const rawOpacity = getOwnProperty(raw, "opacity");
    return {
      ...(rawWidth !== undefined
        ? { width: assertPositiveF32(rawWidth, joinAstPath(astPath, "width")) }
        : {}),
      ...(rawColor !== undefined
        ? { color: assertHexColor(rawColor, joinAstPath(astPath, "color")) }
        : {}),
      ...(rawOpacity !== undefined
        ? {
            opacity: assertRangeF32(rawOpacity, 0, 1, {}, joinAstPath(astPath, "opacity")),
          }
        : {}),
    };
  });
}

function normalizePositiveRect(raw: unknown, astPath: string, seen: Set<object>): Rect {
  assertObjectWithKeys(raw, RECT_KEYS, "Rect", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const x = assertFiniteF32(getOwnProperty(raw, "x"), joinAstPath(astPath, "x"));
    const y = assertFiniteF32(getOwnProperty(raw, "y"), joinAstPath(astPath, "y"));
    const width = assertPositiveF32(getOwnProperty(raw, "width"), joinAstPath(astPath, "width"));
    const height = assertPositiveF32(getOwnProperty(raw, "height"), joinAstPath(astPath, "height"));
    return { x, y, width, height };
  });
}

function normalizeActionSpec(raw: unknown, astPath: string, seen: Set<object>): ActionSpec {
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const effect = getOwnProperty(raw, "effect");
    const optNonNeg = (key: string): number | undefined => {
      const v = getOwnProperty(raw, key);
      return v !== undefined ? assertNonNegativeF32(v, joinAstPath(astPath, key)) : undefined;
    };
    const optPos = (key: string): number | undefined => {
      const v = getOwnProperty(raw, key);
      return v !== undefined ? assertPositiveF32(v, joinAstPath(astPath, key)) : undefined;
    };
    const optDim = (): number | undefined => {
      const v = getOwnProperty(raw, "dimOpacity");
      return v !== undefined
        ? assertRangeF32(v, 0, 1, { maxExclusive: true }, joinAstPath(astPath, "dimOpacity"))
        : undefined;
    };
    const optUntil = (): AttentionUntil | undefined => {
      const v = getOwnProperty(raw, "until");
      return v !== undefined
        ? assertEnumValue(v, ATTENTION_UNTILS, joinAstPath(astPath, "until"))
        : undefined;
    };

    switch (effect) {
      case "reveal": {
        assertAllowedKeys(raw, ACTION_KEYS_REVEAL, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawFrom = getOwnProperty(raw, "from");
        const from =
          rawFrom !== undefined
            ? assertEnumValue(rawFrom, REVEAL_DIRECTIONS, joinAstPath(astPath, "from"))
            : undefined;
        const distancePt = optNonNeg("distancePt");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "reveal",
          target,
          ...(from !== undefined ? { from } : {}),
          ...(distancePt !== undefined ? { distancePt } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "popIn": {
        assertAllowedKeys(raw, ACTION_KEYS_POP_IN, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const fromScale = optPos("fromScale");
        const rawOvershoot = getOwnProperty(raw, "overshoot");
        let overshoot: number | undefined;
        if (rawOvershoot !== undefined) {
          overshoot = assertFiniteF32(rawOvershoot, joinAstPath(astPath, "overshoot"));
          if (overshoot < 1) {
            fail(
              `popIn.overshoot must be >= 1, got ${String(overshoot)}`,
              joinAstPath(astPath, "overshoot"),
            );
          }
        }
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "popIn",
          target,
          ...(fromScale !== undefined ? { fromScale } : {}),
          ...(overshoot !== undefined ? { overshoot } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "wipe": {
        assertAllowedKeys(raw, ACTION_KEYS_WIPE, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawDir = getOwnProperty(raw, "direction");
        const direction =
          rawDir !== undefined
            ? assertEnumValue(rawDir, WIPE_DIRECTIONS, joinAstPath(astPath, "direction"))
            : undefined;
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "wipe",
          target,
          ...(direction !== undefined ? { direction } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "typewriter": {
        assertAllowedKeys(raw, ACTION_KEYS_TYPEWRITER, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawUnit = getOwnProperty(raw, "unit");
        const unit =
          rawUnit !== undefined
            ? assertEnumValue(rawUnit, TEXT_REVEAL_UNITS, joinAstPath(astPath, "unit"))
            : undefined;
        const rawCursor = getOwnProperty(raw, "cursor");
        const cursor =
          rawCursor !== undefined
            ? normalizeTextCursor(rawCursor, joinAstPath(astPath, "cursor"), seen)
            : undefined;
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "typewriter",
          target,
          ...(unit !== undefined ? { unit } : {}),
          ...(cursor !== undefined ? { cursor } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "growBars": {
        assertAllowedKeys(raw, ACTION_KEYS_GROW_BARS, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawOrder = getOwnProperty(raw, "order");
        const order =
          rawOrder !== undefined
            ? assertEnumValue(rawOrder, GROW_BARS_ORDERS, joinAstPath(astPath, "order"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "growBars",
          target,
          ...(order !== undefined ? { order } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "stepBridge": {
        assertAllowedKeys(raw, ACTION_KEYS_STEP_BRIDGE, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "stepBridge",
          target,
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "drawLine": {
        assertAllowedKeys(raw, ACTION_KEYS_DRAW_LINE, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawMode = getOwnProperty(raw, "mode");
        const mode =
          rawMode !== undefined
            ? assertEnumValue(rawMode, STROKE_REVEAL_MODES, joinAstPath(astPath, "mode"))
            : undefined;
        const rawArrow = getOwnProperty(raw, "arrowhead");
        const arrowhead =
          rawArrow !== undefined
            ? assertEnumValue(rawArrow, ARROWHEAD_REVEALS, joinAstPath(astPath, "arrowhead"))
            : undefined;
        const rawMarkers = getOwnProperty(raw, "markers");
        const markers =
          rawMarkers !== undefined
            ? assertEnumValue(rawMarkers, MARKER_REVEALS, joinAstPath(astPath, "markers"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "drawLine",
          target,
          ...(mode !== undefined ? { mode } : {}),
          ...(arrowhead !== undefined ? { arrowhead } : {}),
          ...(markers !== undefined ? { markers } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "drawConnector": {
        assertAllowedKeys(raw, ACTION_KEYS_DRAW_CONNECTOR, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawMode = getOwnProperty(raw, "mode");
        const mode =
          rawMode !== undefined
            ? assertEnumValue(rawMode, STROKE_REVEAL_MODES, joinAstPath(astPath, "mode"))
            : undefined;
        const rawArrow = getOwnProperty(raw, "arrowhead");
        const arrowhead =
          rawArrow !== undefined
            ? assertEnumValue(rawArrow, ARROWHEAD_REVEALS, joinAstPath(astPath, "arrowhead"))
            : undefined;
        const rawIncludeLabels = getOwnProperty(raw, "includeLabels");
        const includeLabels =
          rawIncludeLabels !== undefined
            ? assertBoolean(rawIncludeLabels, joinAstPath(astPath, "includeLabels"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "drawConnector",
          target,
          ...(mode !== undefined ? { mode } : {}),
          ...(arrowhead !== undefined ? { arrowhead } : {}),
          ...(includeLabels !== undefined ? { includeLabels } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "revealRows": {
        assertAllowedKeys(raw, ACTION_KEYS_REVEAL_ROWS, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const rawIncludeHeader = getOwnProperty(raw, "includeHeader");
        const includeHeader =
          rawIncludeHeader !== undefined
            ? assertBoolean(rawIncludeHeader, joinAstPath(astPath, "includeHeader"))
            : undefined;
        const rawGroupSubtrees = getOwnProperty(raw, "groupSubtrees");
        const groupSubtrees =
          rawGroupSubtrees !== undefined
            ? assertBoolean(rawGroupSubtrees, joinAstPath(astPath, "groupSubtrees"))
            : undefined;
        const distancePt = optNonNeg("distancePt");
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "revealRows",
          target,
          ...(includeHeader !== undefined ? { includeHeader } : {}),
          ...(groupSubtrees !== undefined ? { groupSubtrees } : {}),
          ...(distancePt !== undefined ? { distancePt } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "highlight": {
        assertAllowedKeys(raw, ACTION_KEYS_HIGHLIGHT, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const dimOpacity = optDim();
        const until = optUntil();
        const delaySec = optNonNeg("delaySec");
        const rampInSec = optNonNeg("rampInSec");
        const releaseDurationSec = optPos("releaseDurationSec");
        return {
          effect: "highlight",
          target,
          ...(dimOpacity !== undefined ? { dimOpacity } : {}),
          ...(until !== undefined ? { until } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(rampInSec !== undefined ? { rampInSec } : {}),
          ...(releaseDurationSec !== undefined ? { releaseDurationSec } : {}),
        };
      }
      case "focusRow": {
        assertAllowedKeys(raw, ACTION_KEYS_FOCUS_ROW, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const dimOpacity = optDim();
        const until = optUntil();
        const delaySec = optNonNeg("delaySec");
        const rampInSec = optNonNeg("rampInSec");
        const releaseDurationSec = optPos("releaseDurationSec");
        return {
          effect: "focusRow",
          target,
          ...(dimOpacity !== undefined ? { dimOpacity } : {}),
          ...(until !== undefined ? { until } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(rampInSec !== undefined ? { rampInSec } : {}),
          ...(releaseDurationSec !== undefined ? { releaseDurationSec } : {}),
        };
      }
      case "emphasisBox": {
        assertAllowedKeys(raw, ACTION_KEYS_EMPHASIS_BOX, "ActionSpec", astPath);
        const rawTarget = getOwnProperty(raw, "target");
        const rawRect = getOwnProperty(raw, "rect");
        const hasTarget = rawTarget !== undefined;
        const hasRect = rawRect !== undefined;
        if (hasTarget === hasRect) {
          fail("emphasisBox requires exactly one of `target` or `rect`", astPath);
        }
        const target = hasTarget
          ? normalizeTargetSelector(rawTarget, joinAstPath(astPath, "target"), seen)
          : undefined;
        const rect = hasRect
          ? normalizePositiveRect(rawRect, joinAstPath(astPath, "rect"), seen)
          : undefined;
        const rawStrokeColor = getOwnProperty(raw, "strokeColor");
        const strokeColor =
          rawStrokeColor !== undefined
            ? assertHexColor(rawStrokeColor, joinAstPath(astPath, "strokeColor"))
            : undefined;
        const strokeWidth = optPos("strokeWidth");
        const rawStrokeStyle = getOwnProperty(raw, "strokeStyle");
        const strokeStyle =
          rawStrokeStyle !== undefined
            ? assertEnumValue(rawStrokeStyle, STROKE_STYLES, joinAstPath(astPath, "strokeStyle"))
            : undefined;
        const rawFillColor = getOwnProperty(raw, "fillColor");
        const fillColor =
          rawFillColor !== undefined
            ? assertHexColor(rawFillColor, joinAstPath(astPath, "fillColor"))
            : undefined;
        const padding = optNonNeg("padding");
        const radius = optNonNeg("radius");
        const rawPulse = getOwnProperty(raw, "pulse");
        const pulse =
          rawPulse !== undefined
            ? assertBoolean(rawPulse, joinAstPath(astPath, "pulse"))
            : undefined;
        const until = optUntil();
        const delaySec = optNonNeg("delaySec");
        const rampInSec = optNonNeg("rampInSec");
        const releaseDurationSec = optPos("releaseDurationSec");
        return {
          effect: "emphasisBox",
          ...(target !== undefined ? { target } : {}),
          ...(rect !== undefined ? { rect } : {}),
          ...(strokeColor !== undefined ? { strokeColor } : {}),
          ...(strokeWidth !== undefined ? { strokeWidth } : {}),
          ...(strokeStyle !== undefined ? { strokeStyle } : {}),
          ...(fillColor !== undefined ? { fillColor } : {}),
          ...(padding !== undefined ? { padding } : {}),
          ...(radius !== undefined ? { radius } : {}),
          ...(pulse !== undefined ? { pulse } : {}),
          ...(until !== undefined ? { until } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(rampInSec !== undefined ? { rampInSec } : {}),
          ...(releaseDurationSec !== undefined ? { releaseDurationSec } : {}),
        };
      }
      case "pulse": {
        assertAllowedKeys(raw, ACTION_KEYS_PULSE, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const scale = optPos("scale");
        const rawRotate = getOwnProperty(raw, "rotateDeg");
        const rotateDeg =
          rawRotate !== undefined
            ? assertFiniteF32(rawRotate, joinAstPath(astPath, "rotateDeg"))
            : undefined;
        const rawCount = getOwnProperty(raw, "count");
        const count =
          rawCount !== undefined
            ? assertPositiveInteger(rawCount, joinAstPath(astPath, "count"))
            : undefined;
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "pulse",
          target,
          ...(scale !== undefined ? { scale } : {}),
          ...(rotateDeg !== undefined ? { rotateDeg } : {}),
          ...(count !== undefined ? { count } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "kenBurns": {
        assertAllowedKeys(raw, ACTION_KEYS_KEN_BURNS, "ActionSpec", astPath);
        const target = normalizeTargetSelector(
          getOwnProperty(raw, "target"),
          joinAstPath(astPath, "target"),
          seen,
        );
        const fromScale = optPos("fromScale");
        const toScale = optPos("toScale");
        const optF32 = (key: string): number | undefined => {
          const v = getOwnProperty(raw, key);
          return v !== undefined ? assertFiniteF32(v, joinAstPath(astPath, key)) : undefined;
        };
        const fromPanX = optF32("fromPanX");
        const toPanX = optF32("toPanX");
        const fromPanY = optF32("fromPanY");
        const toPanY = optF32("toPanY");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "kenBurns",
          target,
          ...(fromScale !== undefined ? { fromScale } : {}),
          ...(toScale !== undefined ? { toScale } : {}),
          ...(fromPanX !== undefined ? { fromPanX } : {}),
          ...(toPanX !== undefined ? { toPanX } : {}),
          ...(fromPanY !== undefined ? { fromPanY } : {}),
          ...(toPanY !== undefined ? { toPanY } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      default:
        return fail(
          `invalid ActionSpec.effect ${formatUnknownValue(effect)}`,
          joinAstPath(astPath, "effect"),
        );
    }
  });
}

function normalizeBeatSpec(raw: unknown, astPath: string, seen: Set<object>): BeatSpec {
  assertObjectWithKeys(raw, BEAT_KEYS, "BeatSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawId = getOwnProperty(raw, "id");
    const rawCaption = getOwnProperty(raw, "caption");
    const rawSay = getOwnProperty(raw, "say");
    const rawAudioFile = getOwnProperty(raw, "audioFile");
    const rawDurationSec = getOwnProperty(raw, "durationSec");
    const rawPauseAfter = getOwnProperty(raw, "pauseAfter");
    const rawActions = getOwnProperty(raw, "actions");

    let actions: ActionSpec[] | undefined;
    if (rawActions !== undefined) {
      const actionsPath = joinAstPath(astPath, "actions");
      const arr = assertDenseArray(rawActions, actionsPath);
      actions = [];
      for (let i = 0; i < arr.length; i += 1) {
        actions.push(normalizeActionSpec(arr[i], `${actionsPath}[${i}]`, seen));
      }
    }

    return {
      ...(rawId !== undefined
        ? { id: assertNonEmptyString(rawId, joinAstPath(astPath, "id")) }
        : {}),
      ...(rawCaption !== undefined
        ? { caption: assertCaptionString(rawCaption, joinAstPath(astPath, "caption")) }
        : {}),
      ...(rawSay !== undefined
        ? { say: assertSpokenString(rawSay, joinAstPath(astPath, "say")) }
        : {}),
      ...(rawAudioFile !== undefined
        ? { audioFile: assertNonEmptyString(rawAudioFile, joinAstPath(astPath, "audioFile")) }
        : {}),
      ...(rawDurationSec !== undefined
        ? {
            durationSec: assertNonNegativeF32(rawDurationSec, joinAstPath(astPath, "durationSec")),
          }
        : {}),
      ...(rawPauseAfter !== undefined
        ? {
            pauseAfter: assertNonNegativeF32(rawPauseAfter, joinAstPath(astPath, "pauseAfter")),
          }
        : {}),
      ...(actions !== undefined ? { actions } : {}),
    };
  });
}

function normalizeSceneSpec(raw: unknown, astPath: string, seen: Set<object>): SceneSpec {
  assertObjectWithKeys(raw, SCENE_KEYS, "SceneSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const rawId = getOwnProperty(raw, "id");
    const pageId = assertNonEmptyString(
      getOwnProperty(raw, "pageId"),
      joinAstPath(astPath, "pageId"),
    );
    const rawTransition = getOwnProperty(raw, "transition");
    const rawCaptions = getOwnProperty(raw, "captions");
    const beatsPath = joinAstPath(astPath, "beats");
    const rawBeats = assertDenseArray(getOwnProperty(raw, "beats"), beatsPath);
    const beats: BeatSpec[] = [];
    for (let i = 0; i < rawBeats.length; i += 1) {
      beats.push(normalizeBeatSpec(rawBeats[i], `${beatsPath}[${i}]`, seen));
    }

    return {
      ...(rawId !== undefined
        ? { id: assertNonEmptyString(rawId, joinAstPath(astPath, "id")) }
        : {}),
      pageId,
      ...(rawTransition !== undefined
        ? {
            transition: normalizeTransition(
              rawTransition,
              joinAstPath(astPath, "transition"),
              seen,
            ),
          }
        : {}),
      ...(rawCaptions !== undefined
        ? { captions: normalizeSceneCaptions(rawCaptions, joinAstPath(astPath, "captions"), seen) }
        : {}),
      beats,
    };
  });
}

/**
 * Normalizes and validates a `StoryboardInput` / `StoryboardSpec`.
 * Used by `storyboard()` (which rejects duplicate `beat.id` and deep-freezes) and shared
 * with `resolver.ts` and `audit.ts` for raw unbuilt spec validation.
 */
export function normalizeStoryboardSpec(
  raw: unknown,
  options?: { readonly allowDuplicateBeatIds?: boolean },
): StoryboardSpec {
  const seen = new Set<object>();
  assertObjectWithKeys(raw, STORYBOARD_KEYS, "StoryboardSpec", "storyboard");
  return withCycleGuard(raw, "storyboard", seen, () => {
    const rawVoice = getOwnProperty(raw, "voice");
    const rawPronunciations = getOwnProperty(raw, "pronunciations");
    const rawCaptions = getOwnProperty(raw, "captions");
    const rawDefaults = getOwnProperty(raw, "defaults");
    const rawTargetDuration = getOwnProperty(raw, "targetDurationSec");
    const rawScenes = assertDenseArray(getOwnProperty(raw, "scenes"), "scenes");

    const scenes: SceneSpec[] = [];
    const seenBeatIds = new Set<string>();
    for (let s = 0; s < rawScenes.length; s += 1) {
      const normalizedScene = normalizeSceneSpec(rawScenes[s], `scenes[${s}]`, seen);
      if (options?.allowDuplicateBeatIds !== true) {
        for (let b = 0; b < normalizedScene.beats.length; b += 1) {
          const id = normalizedScene.beats[b]?.id;
          if (id !== undefined) {
            if (seenBeatIds.has(id)) {
              fail(`duplicate beat id "${id}"`, `scenes[${s}].beats[${b}].id`);
            }
            seenBeatIds.add(id);
          }
        }
      }
      scenes.push(normalizedScene);
    }

    return {
      ...(rawVoice !== undefined ? { voice: normalizeVoiceSpec(rawVoice, "voice", seen) } : {}),
      ...(rawPronunciations !== undefined
        ? { pronunciations: normalizePronunciations(rawPronunciations, "pronunciations", seen) }
        : {}),
      ...(rawCaptions !== undefined
        ? { captions: normalizeStoryboardCaptions(rawCaptions, "captions", seen) }
        : {}),
      ...(rawDefaults !== undefined
        ? { defaults: normalizeStoryboardDefaults(rawDefaults, "defaults", seen) }
        : {}),
      ...(rawTargetDuration !== undefined
        ? { targetDurationSec: assertPositiveF32(rawTargetDuration, "targetDurationSec") }
        : {}),
      scenes,
    };
  });
}

// ---------------------------------------------------------------------------
// Public storyboard / scene / beat builders
// ---------------------------------------------------------------------------

export function storyboard(input: StoryboardInput): StoryboardSpec {
  return deepFreeze(normalizeStoryboardSpec(input));
}

export function scene(input: SceneInput): SceneSpec {
  return deepFreeze(normalizeSceneSpec(input, "scene", new Set()));
}

export function beat(input: BeatInput): BeatSpec {
  return deepFreeze(normalizeBeatSpec(input, "beat", new Set()));
}

// ---------------------------------------------------------------------------
// 25 typed target-selector builders (zero string heuristics)
// ---------------------------------------------------------------------------

function makeChartTarget(
  id: unknown,
  target: ChartTargetSelector,
  part: unknown,
  builderName: string,
): TargetSelector {
  const validId = assertNonEmptyString(id, `${builderName}.id`);
  const validPart =
    part !== undefined ? assertEnumValue(part, CHART_PARTS, `${builderName}.part`) : undefined;
  return deepFreeze(
    validPart !== undefined
      ? { type: "chart", id: validId, target, part: validPart }
      : { type: "chart", id: validId, target },
  );
}

export function nodeTarget(id: string): TargetSelector {
  return deepFreeze({ type: "node", id: assertNonEmptyString(id, "nodeTarget.id") });
}

export function chartRoleTarget(id: string, role: ChartRole): TargetSelector {
  return deepFreeze({
    type: "chartRole",
    id: assertNonEmptyString(id, "chartRoleTarget.id"),
    role: assertEnumValue(role, CHART_ROLES, "chartRoleTarget.role"),
  });
}

export function barTarget(id: string, category: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "bar", category: assertIndexOrName(category, "barTarget.category") },
    part,
    "barTarget",
  );
}

export function groupedBarTarget(
  id: string,
  selector: { readonly category: IndexOrName; readonly series: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, GROUPED_BAR_INPUT_KEYS, "groupedBarTarget", "groupedBarTarget");
  return makeChartTarget(
    id,
    {
      kind: "groupedBar",
      category: assertIndexOrName(
        getOwnProperty(selector, "category"),
        "groupedBarTarget.category",
      ),
      series: assertIndexOrName(getOwnProperty(selector, "series"), "groupedBarTarget.series"),
    },
    part,
    "groupedBarTarget",
  );
}

export function stackedSegmentTarget(
  id: string,
  selector: { readonly category: IndexOrName; readonly series: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(
    selector,
    STACKED_SEGMENT_INPUT_KEYS,
    "stackedSegmentTarget",
    "stackedSegmentTarget",
  );
  return makeChartTarget(
    id,
    {
      kind: "stackedSegment",
      category: assertIndexOrName(
        getOwnProperty(selector, "category"),
        "stackedSegmentTarget.category",
      ),
      series: assertIndexOrName(getOwnProperty(selector, "series"), "stackedSegmentTarget.series"),
    },
    part,
    "stackedSegmentTarget",
  );
}

export function stackCategoryTarget(
  id: string,
  category: IndexOrName,
  part?: ChartPart,
): TargetSelector {
  return makeChartTarget(
    id,
    {
      kind: "stackCategory",
      category: assertIndexOrName(category, "stackCategoryTarget.category"),
    },
    part,
    "stackCategoryTarget",
  );
}

export function bridgeStepTarget(id: string, step: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "bridgeStep", step: assertIndexOrName(step, "bridgeStepTarget.step") },
    part,
    "bridgeStepTarget",
  );
}

export function seriesTarget(id: string, series: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "series", series: assertIndexOrName(series, "seriesTarget.series") },
    part,
    "seriesTarget",
  );
}

export function rangeTarget(id: string, range: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "range", range: assertIndexOrName(range, "rangeTarget.range") },
    part,
    "rangeTarget",
  );
}

export function xyPointTarget(
  id: string,
  selector: { readonly series: IndexOrName; readonly point: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, XY_POINT_INPUT_KEYS, "xyPointTarget", "xyPointTarget");
  return makeChartTarget(
    id,
    {
      kind: "xyPoint",
      series: assertIndexOrName(getOwnProperty(selector, "series"), "xyPointTarget.series"),
      point: assertIndexOrName(getOwnProperty(selector, "point"), "xyPointTarget.point"),
    },
    part,
    "xyPointTarget",
  );
}

export function sliceTarget(id: string, slice: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "slice", slice: assertIndexOrName(slice, "sliceTarget.slice") },
    part,
    "sliceTarget",
  );
}

export function donutCenterTarget(id: string, part?: ChartPart): TargetSelector {
  return makeChartTarget(id, { kind: "donutCenter" }, part, "donutCenterTarget");
}

export function tileTarget(
  id: string,
  selector: IndexOrName | { readonly group?: IndexOrName; readonly item: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  if (typeof selector === "number" || typeof selector === "string") {
    return makeChartTarget(
      id,
      { kind: "tile", item: assertIndexOrName(selector, "tileTarget.item") },
      part,
      "tileTarget",
    );
  }
  assertObjectWithKeys(selector, TILE_INPUT_KEYS, "tileTarget", "tileTarget");
  const rawGroup = getOwnProperty(selector, "group");
  const item = assertIndexOrName(getOwnProperty(selector, "item"), "tileTarget.item");
  return makeChartTarget(
    id,
    rawGroup !== undefined
      ? { kind: "tile", group: assertIndexOrName(rawGroup, "tileTarget.group"), item }
      : { kind: "tile", item },
    part,
    "tileTarget",
  );
}

export function treemapGroupTarget(
  id: string,
  group: IndexOrName,
  part?: ChartPart,
): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "treemapGroup", group: assertIndexOrName(group, "treemapGroupTarget.group") },
    part,
    "treemapGroupTarget",
  );
}

export function sankeyStageTarget(
  id: string,
  stage: IndexOrName,
  part?: ChartPart,
): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "sankeyStage", stage: assertIndexOrName(stage, "sankeyStageTarget.stage") },
    part,
    "sankeyStageTarget",
  );
}

export function sankeyNodeTarget(
  id: string,
  node: SankeyNodeSelectorInput,
  part?: ChartPart,
): TargetSelector {
  return makeChartTarget(
    id,
    {
      kind: "sankeyNode",
      node: normalizeSankeyNodeSelector(node, "sankeyNodeTarget.node", new Set()),
    },
    part,
    "sankeyNodeTarget",
  );
}

export function sankeyLinkTarget(
  id: string,
  selector: { readonly sourceId: string; readonly targetId: string },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, SANKEY_LINK_INPUT_KEYS, "sankeyLinkTarget", "sankeyLinkTarget");
  return makeChartTarget(
    id,
    {
      kind: "sankeyLink",
      sourceId: assertNonEmptyString(
        getOwnProperty(selector, "sourceId"),
        "sankeyLinkTarget.sourceId",
      ),
      targetId: assertNonEmptyString(
        getOwnProperty(selector, "targetId"),
        "sankeyLinkTarget.targetId",
      ),
    },
    part,
    "sankeyLinkTarget",
  );
}

export function markTarget(
  id: string,
  selector: number | ChartMarkSelectorInput,
  part?: ChartPart,
): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "mark", mark: normalizeChartMarkSelector(selector, "markTarget.mark", new Set()) },
    part,
    "markTarget",
  );
}

export function tableHeaderRowTarget(id: string, row: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableHeaderRow",
    id: assertNonEmptyString(id, "tableHeaderRowTarget.id"),
    row: assertIndexOrName(row, "tableHeaderRowTarget.row"),
  });
}

export function tableBodyRowTarget(id: string, row: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableBodyRow",
    id: assertNonEmptyString(id, "tableBodyRowTarget.id"),
    row: assertIndexOrName(row, "tableBodyRowTarget.row"),
  });
}

export function tableColumnTarget(id: string, column: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableColumn",
    id: assertNonEmptyString(id, "tableColumnTarget.id"),
    column: assertIndexOrName(column, "tableColumnTarget.column"),
  });
}

export function listItemTarget(id: string, item: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "listItem",
    id: assertNonEmptyString(id, "listItemTarget.id"),
    item: assertIndexOrName(item, "listItemTarget.item"),
  });
}

export function diagramConnectorTarget(
  id: string,
  connector: DiagramConnectorSelectorInput,
): TargetSelector {
  return deepFreeze({
    type: "diagramConnector",
    id: assertNonEmptyString(id, "diagramConnectorTarget.id"),
    connector: normalizeDiagramConnectorSelector(
      connector,
      "diagramConnectorTarget.connector",
      new Set(),
    ),
  });
}

export function diagramBusBranchTarget(
  id: string,
  connector: DiagramConnectorSelectorInput,
  branch: IndexOrName,
): TargetSelector {
  return deepFreeze({
    type: "diagramBusBranch",
    id: assertNonEmptyString(id, "diagramBusBranchTarget.id"),
    connector: normalizeDiagramConnectorSelector(
      connector,
      "diagramBusBranchTarget.connector",
      new Set(),
    ),
    branch: assertIndexOrName(branch, "diagramBusBranchTarget.branch"),
  });
}

export function diagramConnectorLabelTarget(
  id: string,
  selector: {
    readonly connector: DiagramConnectorSelectorInput;
    readonly branch?: IndexOrName;
    readonly label: DiagramLabelSelectorInput;
  },
): TargetSelector {
  const validId = assertNonEmptyString(id, "diagramConnectorLabelTarget.id");
  assertObjectWithKeys(
    selector,
    DIAG_LABEL_INPUT_KEYS,
    "diagramConnectorLabelTarget",
    "diagramConnectorLabelTarget",
  );
  const seen = new Set<object>();
  const connector = normalizeDiagramConnectorSelector(
    getOwnProperty(selector, "connector"),
    "diagramConnectorLabelTarget.connector",
    seen,
  );
  const rawBranch = getOwnProperty(selector, "branch");
  const label = normalizeDiagramLabelSelector(
    getOwnProperty(selector, "label"),
    "diagramConnectorLabelTarget.label",
    seen,
  );
  return deepFreeze(
    rawBranch !== undefined
      ? {
          type: "diagramConnectorLabel",
          id: validId,
          connector,
          branch: assertIndexOrName(rawBranch, "diagramConnectorLabelTarget.branch"),
          label,
        }
      : {
          type: "diagramConnectorLabel",
          id: validId,
          connector,
          label,
        },
  );
}
