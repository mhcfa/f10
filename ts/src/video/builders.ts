/**
 * Strict validating DSL builders and frozen `target` selector namespace for `f10` storyboards.
 *
 * Reuses `ts/src/validate.ts` strict own-key/plain-object validation and throws
 * `F10Error("INVALID_VALUE", ..., { astPath? })` on unknown own keys, prototype-chain
 * lookups, malformed values, non-finite numbers, or cyclic inputs.
 */

import type { ChartMarkKind, Rect } from "../audit.js";
import { F10Error, formatUnknownValue } from "../errors.js";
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
  normalizeFiniteF64,
  normalizeFiniteNumber,
  withCycleGuard,
} from "../validate.js";
import { normalizeZero } from "./easing.js";
import { beatKey } from "./pronunciation.js";
import type {
  ChartPart,
  ChartRole,
  EmphasisFillBlend,
  EmphasisStyle,
  SlideDirection,
  SvgDrawFillMode,
  SvgDrawOrder,
  TableSection,
} from "./runtime.js";
import {
  MAX_CAMERA_ZOOM,
  MAX_MUSIC_DUCK_DB,
  MAX_MUSIC_VOLUME_DB,
  MAX_VOICE_SPEED,
  MIN_MUSIC_DUCK_DB,
  MIN_MUSIC_VOLUME_DB,
  MIN_VOICE_SPEED,
  VIDEO_PRESETS,
} from "./spec.js";
import type {
  ActionSpec,
  AttentionUntil,
  BeatSpec,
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
  StoryboardDefaultsSpec,
  StoryboardMusicSpec,
  StoryboardSpec,
  TargetSelector,
  VideoConfig,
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
  readonly beats: readonly BeatInput[];
}

export interface StoryboardInput {
  readonly video?: VideoConfig | keyof typeof VIDEO_PRESETS;
  readonly voice?: VoiceSpec;
  readonly music?: StoryboardMusicSpec;
  readonly pronunciations?: Readonly<Record<string, string>>;
  readonly defaults?: StoryboardDefaultsSpec;
  readonly targetDurationSec?: number;
  readonly scenes: readonly SceneInput[];
}

// ---------------------------------------------------------------------------
// Closed enum & key sets
// ---------------------------------------------------------------------------

const HEX_COLOR_RE = /^#(?:[0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})$/;

const SLIDE_DIRECTIONS: ReadonlySet<SlideDirection> = new Set(["left", "right", "up", "down"]);
const REVEAL_DIRECTIONS: ReadonlySet<RevealDirection> = new Set([
  "none",
  "up",
  "down",
  "left",
  "right",
]);
const REVEAL_CHART_ORDERS: ReadonlySet<RevealChartOrder> = new Set(["category", "series"]);
const SVG_DRAW_FILL_MODES: ReadonlySet<SvgDrawFillMode> = new Set(["traceThenFill", "fade"]);
const SVG_DRAW_ORDERS: ReadonlySet<SvgDrawOrder> = new Set(["sequential", "parallel"]);
const ATTENTION_UNTILS: ReadonlySet<AttentionUntil> = new Set(["nextBeat", "sceneEnd"]);
const TABLE_SECTIONS: ReadonlySet<TableSection> = new Set(["header", "body"]);
const EMPHASIS_STYLES: ReadonlySet<EmphasisStyle> = new Set(["box", "underline", "wash"]);
const EMPHASIS_FILL_BLENDS: ReadonlySet<EmphasisFillBlend> = new Set([
  "auto",
  "multiply",
  "screen",
  "sourceOver",
]);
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
  video: true,
  voice: true,
  music: true,
  pronunciations: true,
  defaults: true,
  targetDurationSec: true,
  scenes: true,
});

const VIDEO_CONFIG_KEYS = keysOf<VideoConfig>({
  widthPx: true,
  heightPx: true,
  fps: true,
});

const VIDEO_PRESET_MAP: ReadonlyMap<string, VideoConfig> = new Map(Object.entries(VIDEO_PRESETS));

const STORYBOARD_MUSIC_KEYS = keysOf<StoryboardMusicSpec>({
  file: true,
  volumeDb: true,
  duckDb: true,
  fadeInSec: true,
  fadeOutSec: true,
  loop: true,
  startOffsetSec: true,
  duckAttackSec: true,
  duckReleaseSec: true,
  duckHoldSec: true,
});

const SCENE_KEYS = keysOf<SceneSpec>({
  id: true,
  pageId: true,
  transition: true,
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

const STORYBOARD_DEFAULTS_KEYS = keysOf<StoryboardDefaultsSpec>({
  beatPauseSec: true,
  sceneEndPauseSec: true,
  transitionDurationSec: true,
  dimOpacity: true,
  releaseDurationSec: true,
  emphasisColor: true,
  emphasisWashColor: true,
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

const RECT_KEYS = keysOf<Rect>({ x: true, y: true, width: true, height: true });

const ACTION_KEYS_REVEAL = keysOf<Extract<ActionSpec, { effect: "reveal" }>>({
  effect: true,
  target: true,
  targets: true,
  from: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_REVEAL_ROWS = keysOf<Extract<ActionSpec, { effect: "revealRows" }>>({
  effect: true,
  target: true,
  targets: true,
  includeHeader: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_REVEAL_CHART = keysOf<Extract<ActionSpec, { effect: "revealChart" }>>({
  effect: true,
  target: true,
  targets: true,
  order: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_DRAW = keysOf<Extract<ActionSpec, { effect: "draw" }>>({
  effect: true,
  target: true,
  targets: true,
  fillMode: true,
  order: true,
  staggerSec: true,
  delaySec: true,
  durationSec: true,
});
const ACTION_KEYS_HIGHLIGHT = keysOf<Extract<ActionSpec, { effect: "highlight" }>>({
  effect: true,
  target: true,
  targets: true,
  rect: true,
  dimOpacity: true,
  padding: true,
  radius: true,
  until: true,
  untilAt: true,
  at: true,
  delaySec: true,
});
const ACTION_KEYS_EMPHASIS_BOX = keysOf<Extract<ActionSpec, { effect: "emphasisBox" }>>({
  effect: true,
  target: true,
  rect: true,
  style: true,
  strokeColor: true,
  strokeWidth: true,
  fillColor: true,
  fillBlend: true,
  padding: true,
  radius: true,
  durationSec: true,
  until: true,
  untilAt: true,
  at: true,
  delaySec: true,
});
const ACTION_KEYS_ZOOM = keysOf<Extract<ActionSpec, { effect: "zoom" }>>({
  effect: true,
  target: true,
  targets: true,
  rect: true,
  paddingPt: true,
  maxZoom: true,
  until: true,
  untilAt: true,
  at: true,
  delaySec: true,
  durationSec: true,
});

const TARGET_NODE_KEYS = keysOf<Extract<TargetSelector, { type: "node" }>>({
  type: true,
  id: true,
});
const TARGET_SPAN_KEYS = keysOf<Extract<TargetSelector, { type: "span" }>>({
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
const TARGET_TABLE_CELL_KEYS = keysOf<Extract<TargetSelector, { type: "tableCell" }>>({
  type: true,
  id: true,
  section: true,
  row: true,
  column: true,
});
const TARGET_LIST_ITEM_KEYS = keysOf<Extract<TargetSelector, { type: "listItem" }>>({
  type: true,
  id: true,
  item: true,
});
const TARGET_DIAG_ANCHOR_KEYS = keysOf<Extract<TargetSelector, { type: "diagramAnchor" }>>({
  type: true,
  id: true,
  anchor: true,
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
const TARGET_SVG_ELEMENT_KEYS = keysOf<Extract<TargetSelector, { type: "svgElement" }>>({
  type: true,
  id: true,
  elementId: true,
});
const TARGET_SANKEY_PATH_KEYS = keysOf<Extract<TargetSelector, { type: "sankeyPath" }>>({
  type: true,
  id: true,
  nodes: true,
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
const TABLE_CELL_INPUT_KEYS = keysOf<
  Omit<Extract<TargetSelector, { type: "tableCell" }>, "type" | "id">
>({
  section: true,
  row: true,
  column: true,
});
const DIAG_LABEL_INPUT_KEYS = keysOf<
  Omit<Extract<TargetSelector, { type: "diagramConnectorLabel" }>, "type" | "id">
>({
  connector: true,
  branch: true,
  label: true,
});

const MARK_KIND_KEYS = keysOf<{ readonly kind: ChartMarkKind; readonly index?: number }>({
  kind: true,
  index: true,
});
const MARK_LABEL_KEYS = keysOf<{ readonly label: string; readonly kind?: ChartMarkKind }>({
  label: true,
  kind: true,
});

const SANKEY_NODE_ID_KEYS = keysOf<{ readonly nodeId: string }>({
  nodeId: true,
});
const SANKEY_NODE_LABEL_KEYS = keysOf<{ readonly label: string }>({
  label: true,
});

const CONN_EDGE_KEYS = keysOf<{ readonly fromAnchor: string; readonly toAnchor: string }>({
  fromAnchor: true,
  toAnchor: true,
});
const CONN_BUS_KEYS = keysOf<{ readonly fromAnchor: string }>({
  fromAnchor: true,
});

const LABEL_ELEMENT_ID_KEYS = keysOf<{ readonly elementId: string }>({
  elementId: true,
});

// ---------------------------------------------------------------------------
// Primitive validation helpers (1:1 with Rust frame.rs bounds)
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
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const hasNodeId = Object.hasOwn(raw, "nodeId");
    const hasLabel = Object.hasOwn(raw, "label");
    if (hasNodeId && !hasLabel) {
      assertAllowedKeys(raw, SANKEY_NODE_ID_KEYS, "SankeyNodeSelector", astPath);
      return {
        nodeId: assertNonEmptyString(getOwnProperty(raw, "nodeId"), joinAstPath(astPath, "nodeId")),
      };
    }
    if (hasLabel && !hasNodeId) {
      assertAllowedKeys(raw, SANKEY_NODE_LABEL_KEYS, "SankeyNodeSelector", astPath);
      return {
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
    return assertNonNegativeInteger(raw, astPath);
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const hasLabel = Object.hasOwn(raw, "label");
    const hasIndex = Object.hasOwn(raw, "index");
    const hasKind = Object.hasOwn(raw, "kind");
    if (hasLabel && hasIndex) {
      fail('ChartMarkSelector cannot specify both "label" and "index"', astPath);
    }
    if (hasLabel) {
      assertAllowedKeys(raw, MARK_LABEL_KEYS, "ChartMarkSelector", astPath);
      const label = assertNonEmptyString(
        getOwnProperty(raw, "label"),
        joinAstPath(astPath, "label"),
        { allowWhitespaceOnly: true },
      );
      const rawKind = getOwnProperty(raw, "kind");
      return rawKind !== undefined
        ? {
            label,
            kind: assertEnumValue(rawKind, CHART_MARK_KINDS, joinAstPath(astPath, "kind")),
          }
        : { label };
    }
    if (hasKind) {
      assertAllowedKeys(raw, MARK_KIND_KEYS, "ChartMarkSelector", astPath);
      const kind = assertEnumValue(
        getOwnProperty(raw, "kind"),
        CHART_MARK_KINDS,
        joinAstPath(astPath, "kind"),
      );
      const rawIndex = getOwnProperty(raw, "index");
      return rawIndex !== undefined
        ? {
            kind,
            index: assertNonNegativeInteger(rawIndex, joinAstPath(astPath, "index")),
          }
        : { kind };
    }
    return fail(
      "ChartMarkSelector must be a non-negative integer, { kind, index? }, or { label, kind? }",
      astPath,
    );
  });
}

function normalizeDiagramConnectorSelector(
  raw: unknown,
  astPath: string,
  seen: Set<object>,
): DiagramConnectorSelector {
  if (typeof raw === "number") {
    return assertNonNegativeInteger(raw, astPath);
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const hasFrom = Object.hasOwn(raw, "fromAnchor");
    const hasTo = Object.hasOwn(raw, "toAnchor");
    if (hasFrom && hasTo) {
      assertAllowedKeys(raw, CONN_EDGE_KEYS, "DiagramConnectorSelector", astPath);
      return {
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
      assertAllowedKeys(raw, CONN_BUS_KEYS, "DiagramConnectorSelector", astPath);
      return {
        fromAnchor: assertNonEmptyString(
          getOwnProperty(raw, "fromAnchor"),
          joinAstPath(astPath, "fromAnchor"),
        ),
      };
    }
    return fail(
      "DiagramConnectorSelector must be a non-negative integer, { fromAnchor, toAnchor }, or { fromAnchor }",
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
    return assertNonNegativeInteger(raw, astPath);
  }
  assertObjectInput(raw, astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    assertAllowedKeys(raw, LABEL_ELEMENT_ID_KEYS, "DiagramLabelSelector", astPath);
    return {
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
      case "span":
        assertAllowedKeys(raw, TARGET_SPAN_KEYS, "TargetSelector", astPath);
        return {
          type: "span",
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
      case "tableCell": {
        assertAllowedKeys(raw, TARGET_TABLE_CELL_KEYS, "TargetSelector", astPath);
        const id = assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id"));
        const rawSection = getOwnProperty(raw, "section");
        const row = assertIndexOrName(getOwnProperty(raw, "row"), joinAstPath(astPath, "row"));
        const column = assertIndexOrName(
          getOwnProperty(raw, "column"),
          joinAstPath(astPath, "column"),
        );
        return rawSection !== undefined
          ? {
              type: "tableCell",
              id,
              section: assertEnumValue(rawSection, TABLE_SECTIONS, joinAstPath(astPath, "section")),
              row,
              column,
            }
          : { type: "tableCell", id, row, column };
      }
      case "listItem":
        assertAllowedKeys(raw, TARGET_LIST_ITEM_KEYS, "TargetSelector", astPath);
        return {
          type: "listItem",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          item: assertIndexOrName(getOwnProperty(raw, "item"), joinAstPath(astPath, "item")),
        };
      case "diagramAnchor":
        assertAllowedKeys(raw, TARGET_DIAG_ANCHOR_KEYS, "TargetSelector", astPath);
        return {
          type: "diagramAnchor",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          anchor: assertNonEmptyString(
            getOwnProperty(raw, "anchor"),
            joinAstPath(astPath, "anchor"),
          ),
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
      case "svgElement":
        assertAllowedKeys(raw, TARGET_SVG_ELEMENT_KEYS, "TargetSelector", astPath);
        return {
          type: "svgElement",
          id: assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id")),
          elementId: assertNonEmptyString(
            getOwnProperty(raw, "elementId"),
            joinAstPath(astPath, "elementId"),
          ),
        };
      case "sankeyPath": {
        assertAllowedKeys(raw, TARGET_SANKEY_PATH_KEYS, "TargetSelector", astPath);
        const id = assertNonEmptyString(getOwnProperty(raw, "id"), joinAstPath(astPath, "id"));
        const nodesPath = joinAstPath(astPath, "nodes");
        const rawNodes = assertDenseArray(getOwnProperty(raw, "nodes"), nodesPath);
        if (rawNodes.length < 2) {
          fail("sankeyPath `nodes` must contain at least 2 entries", nodesPath);
        }
        const nodes: SankeyNodeSelector[] = [];
        for (let i = 0; i < rawNodes.length; i += 1) {
          nodes.push(normalizeSankeyNodeSelector(rawNodes[i], `${nodesPath}[${i}]`, seen));
        }
        return { type: "sankeyPath", id, nodes };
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
// Normalizers for Voice, Defaults, Transition, Action, Beat, Scene, Storyboard
// ---------------------------------------------------------------------------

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

function assertFiniteF64(value: unknown, astPath: string): number {
  if (typeof value !== "number") {
    fail(`expected finite number, got ${formatUnknownValue(value)}`, astPath);
  }
  return normalizeFiniteF64(value, astPath);
}

function normalizeStoryboardVideo(raw: unknown, astPath: string, seen: Set<object>): VideoConfig {
  if (typeof raw === "string") {
    const preset = VIDEO_PRESET_MAP.get(raw);
    if (preset === undefined) {
      const valid = [...VIDEO_PRESET_MAP.keys()].join(", ");
      fail(`unknown video preset "${raw}" (expected one of: ${valid})`, astPath);
    }
    return {
      widthPx: preset.widthPx,
      heightPx: preset.heightPx,
      fps: preset.fps,
    };
  }
  assertObjectWithKeys(raw, VIDEO_CONFIG_KEYS, "VideoConfig", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const widthPx = assertFiniteF64(
      getOwnProperty(raw, "widthPx"),
      joinAstPath(astPath, "widthPx"),
    );
    const heightPx = assertFiniteF64(
      getOwnProperty(raw, "heightPx"),
      joinAstPath(astPath, "heightPx"),
    );
    const fps = assertFiniteF64(getOwnProperty(raw, "fps"), joinAstPath(astPath, "fps"));
    return { widthPx, heightPx, fps };
  });
}

/**
 * Normalizes and validates a `StoryboardMusicSpec` object (strict own-key checks, required
 * non-empty `file`, finite range/non-negative bounds, cycle protection, and `-0` normalization).
 *
 * @internal
 */
function normalizeStoryboardMusicSpec(
  raw: unknown,
  astPath = "music",
  seen: Set<object> = new Set(),
): StoryboardMusicSpec {
  assertObjectWithKeys(raw, STORYBOARD_MUSIC_KEYS, "StoryboardMusicSpec", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const file = assertNonEmptyString(getOwnProperty(raw, "file"), joinAstPath(astPath, "file"));
    const rawVolumeDb = getOwnProperty(raw, "volumeDb");
    const rawDuckDb = getOwnProperty(raw, "duckDb");
    const rawFadeIn = getOwnProperty(raw, "fadeInSec");
    const rawFadeOut = getOwnProperty(raw, "fadeOutSec");
    const rawLoop = getOwnProperty(raw, "loop");
    const rawStartOffset = getOwnProperty(raw, "startOffsetSec");
    const rawDuckAttack = getOwnProperty(raw, "duckAttackSec");
    const rawDuckRelease = getOwnProperty(raw, "duckReleaseSec");
    const rawDuckHold = getOwnProperty(raw, "duckHoldSec");

    return {
      file,
      ...(rawVolumeDb !== undefined
        ? {
            volumeDb: assertRangeF32(
              rawVolumeDb,
              MIN_MUSIC_VOLUME_DB,
              MAX_MUSIC_VOLUME_DB,
              {},
              joinAstPath(astPath, "volumeDb"),
            ),
          }
        : {}),
      ...(rawDuckDb !== undefined
        ? {
            duckDb: assertRangeF32(
              rawDuckDb,
              MIN_MUSIC_DUCK_DB,
              MAX_MUSIC_DUCK_DB,
              {},
              joinAstPath(astPath, "duckDb"),
            ),
          }
        : {}),
      ...(rawFadeIn !== undefined
        ? { fadeInSec: assertNonNegativeF32(rawFadeIn, joinAstPath(astPath, "fadeInSec")) }
        : {}),
      ...(rawFadeOut !== undefined
        ? { fadeOutSec: assertNonNegativeF32(rawFadeOut, joinAstPath(astPath, "fadeOutSec")) }
        : {}),
      ...(rawLoop !== undefined
        ? { loop: assertBoolean(rawLoop, joinAstPath(astPath, "loop")) }
        : {}),
      ...(rawStartOffset !== undefined
        ? {
            startOffsetSec: assertNonNegativeF32(
              rawStartOffset,
              joinAstPath(astPath, "startOffsetSec"),
            ),
          }
        : {}),
      ...(rawDuckAttack !== undefined
        ? {
            duckAttackSec: assertNonNegativeF32(
              rawDuckAttack,
              joinAstPath(astPath, "duckAttackSec"),
            ),
          }
        : {}),
      ...(rawDuckRelease !== undefined
        ? {
            duckReleaseSec: assertNonNegativeF32(
              rawDuckRelease,
              joinAstPath(astPath, "duckReleaseSec"),
            ),
          }
        : {}),
      ...(rawDuckHold !== undefined
        ? { duckHoldSec: assertNonNegativeF32(rawDuckHold, joinAstPath(astPath, "duckHoldSec")) }
        : {}),
    };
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
    const rawEmphasisWashColor = getOwnProperty(raw, "emphasisWashColor");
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
      ...(rawEmphasisWashColor !== undefined
        ? {
            emphasisWashColor: assertHexColor(
              rawEmphasisWashColor,
              joinAstPath(astPath, "emphasisWashColor"),
            ),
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

function normalizeCameraRect(raw: unknown, astPath: string, seen: Set<object>): Rect {
  assertObjectWithKeys(raw, RECT_KEYS, "Rect", astPath);
  return withCycleGuard(raw, astPath, seen, () => {
    const x = assertNonNegativeF32(getOwnProperty(raw, "x"), joinAstPath(astPath, "x"));
    const y = assertNonNegativeF32(getOwnProperty(raw, "y"), joinAstPath(astPath, "y"));
    const width = assertPositiveF32(getOwnProperty(raw, "width"), joinAstPath(astPath, "width"));
    const height = assertPositiveF32(getOwnProperty(raw, "height"), joinAstPath(astPath, "height"));
    return { x, y, width, height };
  });
}

interface NormalizedAttentionTiming {
  readonly until?: AttentionUntil;
  readonly untilAt?: number;
  readonly at?: number;
  readonly delaySec?: number;
}

function normalizeAttentionTiming(
  raw: object,
  effect: "highlight" | "emphasisBox" | "zoom",
  astPath: string,
): NormalizedAttentionTiming {
  const rawUntil = getOwnProperty(raw, "until");
  const until =
    rawUntil !== undefined
      ? assertEnumValue(rawUntil, ATTENTION_UNTILS, joinAstPath(astPath, "until"))
      : undefined;
  const rawAt = getOwnProperty(raw, "at");
  const at =
    rawAt !== undefined
      ? assertRangeF32(rawAt, 0, 1, { maxExclusive: true }, joinAstPath(astPath, "at"))
      : undefined;
  const rawUntilAt = getOwnProperty(raw, "untilAt");
  const untilAt =
    rawUntilAt !== undefined
      ? assertRangeF32(rawUntilAt, 0, 1, { minExclusive: true }, joinAstPath(astPath, "untilAt"))
      : undefined;
  const rawDelaySec = getOwnProperty(raw, "delaySec");
  const delaySec =
    rawDelaySec !== undefined
      ? assertNonNegativeF32(rawDelaySec, joinAstPath(astPath, "delaySec"))
      : undefined;
  if (at !== undefined && delaySec !== undefined) {
    fail(`${effect} cannot combine \`at\` and \`delaySec\``, astPath);
  }
  if (untilAt !== undefined && until !== undefined) {
    fail(`${effect} cannot combine \`untilAt\` and \`until\``, astPath);
  }
  if (untilAt !== undefined && delaySec !== undefined) {
    fail(`${effect} cannot combine \`untilAt\` and \`delaySec\``, astPath);
  }
  if (at !== undefined && untilAt !== undefined && at >= untilAt) {
    fail(`${effect} \`at\` (${at}) must be strictly less than \`untilAt\` (${untilAt})`, astPath);
  }
  return {
    ...(until !== undefined ? { until } : {}),
    ...(untilAt !== undefined ? { untilAt } : {}),
    ...(at !== undefined ? { at } : {}),
    ...(delaySec !== undefined ? { delaySec } : {}),
  };
}

function isPageSpotlightSelector(t: TargetSelector): boolean {
  return t.type === "node" || t.type === "span" || t.type === "svgElement";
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

    const normalizeEntranceTargets = (
      effectName: "reveal" | "revealRows" | "revealChart" | "draw",
    ): { readonly target?: TargetSelector; readonly targets?: readonly TargetSelector[] } => {
      const rawTarget = getOwnProperty(raw, "target");
      const rawTargets = getOwnProperty(raw, "targets");
      const hasTarget = rawTarget !== undefined;
      const hasTargets = rawTargets !== undefined;
      if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) !== 1) {
        fail(`${effectName} requires exactly one of \`target\` or \`targets\``, astPath);
      }
      if (hasTarget) {
        return {
          target: normalizeTargetSelector(rawTarget, joinAstPath(astPath, "target"), seen),
        };
      }
      const targetsPath = joinAstPath(astPath, "targets");
      const arr = assertDenseArray(rawTargets, targetsPath);
      const targets: TargetSelector[] = [];
      for (let i = 0; i < arr.length; i += 1) {
        targets.push(normalizeTargetSelector(arr[i], `${targetsPath}[${i}]`, seen));
      }
      return { targets };
    };

    switch (effect) {
      case "reveal": {
        assertAllowedKeys(raw, ACTION_KEYS_REVEAL, "ActionSpec", astPath);
        const tgt = normalizeEntranceTargets("reveal");
        const rawFrom = getOwnProperty(raw, "from");
        const from =
          rawFrom !== undefined
            ? assertEnumValue(rawFrom, REVEAL_DIRECTIONS, joinAstPath(astPath, "from"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "reveal",
          ...tgt,
          ...(from !== undefined ? { from } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "revealRows": {
        assertAllowedKeys(raw, ACTION_KEYS_REVEAL_ROWS, "ActionSpec", astPath);
        const tgt = normalizeEntranceTargets("revealRows");
        const rawIncludeHeader = getOwnProperty(raw, "includeHeader");
        const includeHeader =
          rawIncludeHeader !== undefined
            ? assertBoolean(rawIncludeHeader, joinAstPath(astPath, "includeHeader"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "revealRows",
          ...tgt,
          ...(includeHeader !== undefined ? { includeHeader } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "draw": {
        assertAllowedKeys(raw, ACTION_KEYS_DRAW, "ActionSpec", astPath);
        const tgt = normalizeEntranceTargets("draw");
        const rawFillMode = getOwnProperty(raw, "fillMode");
        const fillMode =
          rawFillMode !== undefined
            ? assertEnumValue(rawFillMode, SVG_DRAW_FILL_MODES, joinAstPath(astPath, "fillMode"))
            : undefined;
        const rawOrder = getOwnProperty(raw, "order");
        const order =
          rawOrder !== undefined
            ? assertEnumValue(rawOrder, SVG_DRAW_ORDERS, joinAstPath(astPath, "order"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "draw",
          ...tgt,
          ...(fillMode !== undefined ? { fillMode } : {}),
          ...(order !== undefined ? { order } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "revealChart": {
        assertAllowedKeys(raw, ACTION_KEYS_REVEAL_CHART, "ActionSpec", astPath);
        const tgt = normalizeEntranceTargets("revealChart");
        const rawOrder = getOwnProperty(raw, "order");
        const order =
          rawOrder !== undefined
            ? assertEnumValue(rawOrder, REVEAL_CHART_ORDERS, joinAstPath(astPath, "order"))
            : undefined;
        const staggerSec = optNonNeg("staggerSec");
        const delaySec = optNonNeg("delaySec");
        const durationSec = optPos("durationSec");
        return {
          effect: "revealChart",
          ...tgt,
          ...(order !== undefined ? { order } : {}),
          ...(staggerSec !== undefined ? { staggerSec } : {}),
          ...(delaySec !== undefined ? { delaySec } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
        };
      }
      case "highlight": {
        assertAllowedKeys(raw, ACTION_KEYS_HIGHLIGHT, "ActionSpec", astPath);
        const rawTarget = getOwnProperty(raw, "target");
        const rawTargets = getOwnProperty(raw, "targets");
        const rawRect = getOwnProperty(raw, "rect");
        const hasTarget = rawTarget !== undefined;
        const hasTargets = rawTargets !== undefined;
        const hasRect = rawRect !== undefined;
        if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
          fail("highlight requires exactly one of `target`, `targets`, or `rect`", astPath);
        }
        const target = hasTarget
          ? normalizeTargetSelector(rawTarget, joinAstPath(astPath, "target"), seen)
          : undefined;
        let targets: TargetSelector[] | undefined;
        if (hasTargets) {
          const targetsPath = joinAstPath(astPath, "targets");
          const arr = assertDenseArray(rawTargets, targetsPath);
          targets = [];
          for (let i = 0; i < arr.length; i += 1) {
            targets.push(normalizeTargetSelector(arr[i], `${targetsPath}[${i}]`, seen));
          }
        }
        const rect = hasRect
          ? normalizePositiveRect(rawRect, joinAstPath(astPath, "rect"), seen)
          : undefined;
        const dimOpacity = optDim();
        const padding = optNonNeg("padding");
        const radius = optNonNeg("radius");
        const nonPageSpotlightTarget =
          (target !== undefined && !isPageSpotlightSelector(target)) ||
          (targets !== undefined && targets.some((t) => !isPageSpotlightSelector(t)));
        if (nonPageSpotlightTarget) {
          if (padding !== undefined) {
            fail(
              "highlight `padding` is valid only with `target.node(id)`, `target.span(id)`, `target.svgElement(id, elementId)`, node/span/svgElement `targets`, or `rect`",
              joinAstPath(astPath, "padding"),
            );
          }
          if (radius !== undefined) {
            fail(
              "highlight `radius` is valid only with `target.node(id)`, `target.span(id)`, `target.svgElement(id, elementId)`, node/span/svgElement `targets`, or `rect`",
              joinAstPath(astPath, "radius"),
            );
          }
        }
        const timing = normalizeAttentionTiming(raw, "highlight", astPath);
        return {
          effect: "highlight",
          ...(target !== undefined ? { target } : {}),
          ...(targets !== undefined ? { targets } : {}),
          ...(rect !== undefined ? { rect } : {}),
          ...(dimOpacity !== undefined ? { dimOpacity } : {}),
          ...(padding !== undefined ? { padding } : {}),
          ...(radius !== undefined ? { radius } : {}),
          ...timing,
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
        const rawStyle = getOwnProperty(raw, "style");
        const style =
          rawStyle !== undefined
            ? assertEnumValue(rawStyle, EMPHASIS_STYLES, joinAstPath(astPath, "style"))
            : undefined;
        const effectiveStyle: EmphasisStyle = style ?? "box";
        const rawStrokeColor = getOwnProperty(raw, "strokeColor");
        const strokeColor =
          rawStrokeColor !== undefined
            ? assertHexColor(rawStrokeColor, joinAstPath(astPath, "strokeColor"))
            : undefined;
        const strokeWidth = optPos("strokeWidth");
        const rawFillColor = getOwnProperty(raw, "fillColor");
        const fillColor =
          rawFillColor !== undefined
            ? assertHexColor(rawFillColor, joinAstPath(astPath, "fillColor"))
            : undefined;
        const rawFillBlend = getOwnProperty(raw, "fillBlend");
        const fillBlend =
          rawFillBlend !== undefined
            ? assertEnumValue(rawFillBlend, EMPHASIS_FILL_BLENDS, joinAstPath(astPath, "fillBlend"))
            : undefined;
        if (effectiveStyle === "underline" && fillColor !== undefined) {
          fail(
            'emphasisBox style "underline" forbids `fillColor`',
            joinAstPath(astPath, "fillColor"),
          );
        }
        if (effectiveStyle === "wash" && strokeColor !== undefined) {
          fail(
            'emphasisBox style "wash" forbids `strokeColor`',
            joinAstPath(astPath, "strokeColor"),
          );
        }
        if (effectiveStyle === "wash" && strokeWidth !== undefined) {
          fail(
            'emphasisBox style "wash" forbids `strokeWidth`',
            joinAstPath(astPath, "strokeWidth"),
          );
        }
        const padding = optNonNeg("padding");
        const radius = optNonNeg("radius");
        const durationSec = optPos("durationSec");
        const timing = normalizeAttentionTiming(raw, "emphasisBox", astPath);
        return {
          effect: "emphasisBox",
          ...(target !== undefined ? { target } : {}),
          ...(rect !== undefined ? { rect } : {}),
          ...(style !== undefined ? { style } : {}),
          ...(strokeColor !== undefined ? { strokeColor } : {}),
          ...(strokeWidth !== undefined ? { strokeWidth } : {}),
          ...(fillColor !== undefined ? { fillColor } : {}),
          ...(fillBlend !== undefined ? { fillBlend } : {}),
          ...(padding !== undefined ? { padding } : {}),
          ...(radius !== undefined ? { radius } : {}),
          ...(durationSec !== undefined ? { durationSec } : {}),
          ...timing,
        };
      }
      case "zoom": {
        assertAllowedKeys(raw, ACTION_KEYS_ZOOM, "ActionSpec", astPath);
        const rawTarget = getOwnProperty(raw, "target");
        const rawTargets = getOwnProperty(raw, "targets");
        const rawRect = getOwnProperty(raw, "rect");
        const hasTarget = rawTarget !== undefined;
        const hasTargets = rawTargets !== undefined;
        const hasRect = rawRect !== undefined;
        if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
          fail("zoom requires exactly one of `target`, `targets`, or `rect`", astPath);
        }
        const target = hasTarget
          ? normalizeTargetSelector(rawTarget, joinAstPath(astPath, "target"), seen)
          : undefined;
        let targets: TargetSelector[] | undefined;
        if (hasTargets) {
          const targetsPath = joinAstPath(astPath, "targets");
          const arr = assertDenseArray(rawTargets, targetsPath);
          targets = [];
          for (let i = 0; i < arr.length; i += 1) {
            targets.push(normalizeTargetSelector(arr[i], `${targetsPath}[${i}]`, seen));
          }
        }
        const rect = hasRect
          ? normalizeCameraRect(rawRect, joinAstPath(astPath, "rect"), seen)
          : undefined;
        const paddingPt = optNonNeg("paddingPt");
        const rawMaxZoom = getOwnProperty(raw, "maxZoom");
        const maxZoom =
          rawMaxZoom !== undefined
            ? assertRangeF32(
                rawMaxZoom,
                1,
                MAX_CAMERA_ZOOM,
                { minExclusive: true },
                joinAstPath(astPath, "maxZoom"),
              )
            : undefined;
        const timing = normalizeAttentionTiming(raw, "zoom", astPath);
        const durationSec = optNonNeg("durationSec");
        return {
          effect: "zoom",
          ...(target !== undefined ? { target } : {}),
          ...(targets !== undefined ? { targets } : {}),
          ...(rect !== undefined ? { rect } : {}),
          ...(paddingPt !== undefined ? { paddingPt } : {}),
          ...(maxZoom !== undefined ? { maxZoom } : {}),
          ...timing,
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
      beats,
    };
  });
}

/**
 * Normalizes and validates a `StoryboardInput` / `StoryboardSpec`.
 * Used by `storyboard()` (which rejects duplicate `beat.id` and deep-freezes) and shared
 * with `resolver.ts` for raw unbuilt spec validation.
 */
export function normalizeStoryboardSpec(
  raw: unknown,
  options?: { readonly allowDuplicateBeatIds?: boolean },
): StoryboardSpec {
  const seen = new Set<object>();
  assertObjectWithKeys(raw, STORYBOARD_KEYS, "StoryboardSpec", "storyboard");
  return withCycleGuard(raw, "storyboard", seen, () => {
    const rawVideo = getOwnProperty(raw, "video");
    const rawVoice = getOwnProperty(raw, "voice");
    const rawMusic = getOwnProperty(raw, "music");
    const rawPronunciations = getOwnProperty(raw, "pronunciations");
    const rawDefaults = getOwnProperty(raw, "defaults");
    const rawTargetDuration = getOwnProperty(raw, "targetDurationSec");
    const rawScenes = assertDenseArray(getOwnProperty(raw, "scenes"), "scenes");

    const scenes: SceneSpec[] = [];
    const seenBeatIds = new Set<string>();
    const seenBeatKeys = new Set<string>();
    for (let s = 0; s < rawScenes.length; s += 1) {
      const normalizedScene = normalizeSceneSpec(rawScenes[s], `scenes[${s}]`, seen);
      if (options?.allowDuplicateBeatIds !== true) {
        for (let b = 0; b < normalizedScene.beats.length; b += 1) {
          const id = normalizedScene.beats[b]?.id;
          const key = beatKey(s, b, id);
          if (id !== undefined && seenBeatIds.has(id)) {
            fail(`duplicate beat id "${id}"`, `scenes[${s}].beats[${b}].id`);
          }
          if (seenBeatKeys.has(key)) {
            fail(
              `duplicate beat key "${key}"`,
              id !== undefined ? `scenes[${s}].beats[${b}].id` : `scenes[${s}].beats[${b}]`,
            );
          }
          if (id !== undefined) {
            seenBeatIds.add(id);
          }
          seenBeatKeys.add(key);
        }
      }
      scenes.push(normalizedScene);
    }

    return {
      ...(rawVideo !== undefined
        ? { video: normalizeStoryboardVideo(rawVideo, "video", seen) }
        : {}),
      ...(rawVoice !== undefined ? { voice: normalizeVoiceSpec(rawVoice, "voice", seen) } : {}),
      ...(rawMusic !== undefined
        ? { music: normalizeStoryboardMusicSpec(rawMusic, "music", seen) }
        : {}),
      ...(rawPronunciations !== undefined
        ? { pronunciations: normalizePronunciations(rawPronunciations, "pronunciations", seen) }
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
// Frozen `target` selector namespace (30 typed builders, zero string heuristics)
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

function node(id: string): TargetSelector {
  return deepFreeze({ type: "node", id: assertNonEmptyString(id, "target.node.id") });
}

function span(id: string): TargetSelector {
  return deepFreeze({ type: "span", id: assertNonEmptyString(id, "target.span.id") });
}

function chartRole(id: string, role: ChartRole): TargetSelector {
  return deepFreeze({
    type: "chartRole",
    id: assertNonEmptyString(id, "target.chartRole.id"),
    role: assertEnumValue(role, CHART_ROLES, "target.chartRole.role"),
  });
}

function bar(id: string, category: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "bar", category: assertIndexOrName(category, "target.bar.category") },
    part,
    "target.bar",
  );
}

function groupedBar(
  id: string,
  selector: { readonly category: IndexOrName; readonly series: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, GROUPED_BAR_INPUT_KEYS, "target.groupedBar", "target.groupedBar");
  return makeChartTarget(
    id,
    {
      kind: "groupedBar",
      category: assertIndexOrName(
        getOwnProperty(selector, "category"),
        "target.groupedBar.category",
      ),
      series: assertIndexOrName(getOwnProperty(selector, "series"), "target.groupedBar.series"),
    },
    part,
    "target.groupedBar",
  );
}

function stackedSegment(
  id: string,
  selector: { readonly category: IndexOrName; readonly series: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(
    selector,
    STACKED_SEGMENT_INPUT_KEYS,
    "target.stackedSegment",
    "target.stackedSegment",
  );
  return makeChartTarget(
    id,
    {
      kind: "stackedSegment",
      category: assertIndexOrName(
        getOwnProperty(selector, "category"),
        "target.stackedSegment.category",
      ),
      series: assertIndexOrName(getOwnProperty(selector, "series"), "target.stackedSegment.series"),
    },
    part,
    "target.stackedSegment",
  );
}

function stackCategory(id: string, category: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    {
      kind: "stackCategory",
      category: assertIndexOrName(category, "target.stackCategory.category"),
    },
    part,
    "target.stackCategory",
  );
}

function bridgeStep(id: string, step: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "bridgeStep", step: assertIndexOrName(step, "target.bridgeStep.step") },
    part,
    "target.bridgeStep",
  );
}

function series(id: string, seriesRef: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "series", series: assertIndexOrName(seriesRef, "target.series.series") },
    part,
    "target.series",
  );
}

function range(id: string, rangeRef: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "range", range: assertIndexOrName(rangeRef, "target.range.range") },
    part,
    "target.range",
  );
}

function xyPoint(
  id: string,
  selector: { readonly series: IndexOrName; readonly point: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, XY_POINT_INPUT_KEYS, "target.xyPoint", "target.xyPoint");
  return makeChartTarget(
    id,
    {
      kind: "xyPoint",
      series: assertIndexOrName(getOwnProperty(selector, "series"), "target.xyPoint.series"),
      point: assertIndexOrName(getOwnProperty(selector, "point"), "target.xyPoint.point"),
    },
    part,
    "target.xyPoint",
  );
}

function slice(id: string, sliceRef: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "slice", slice: assertIndexOrName(sliceRef, "target.slice.slice") },
    part,
    "target.slice",
  );
}

function donutCenter(id: string, part?: ChartPart): TargetSelector {
  return makeChartTarget(id, { kind: "donutCenter" }, part, "target.donutCenter");
}

function tile(
  id: string,
  selector: IndexOrName | { readonly group?: IndexOrName; readonly item: IndexOrName },
  part?: ChartPart,
): TargetSelector {
  if (typeof selector === "number" || typeof selector === "string") {
    return makeChartTarget(
      id,
      { kind: "tile", item: assertIndexOrName(selector, "target.tile.item") },
      part,
      "target.tile",
    );
  }
  assertObjectWithKeys(selector, TILE_INPUT_KEYS, "target.tile", "target.tile");
  const rawGroup = getOwnProperty(selector, "group");
  const item = assertIndexOrName(getOwnProperty(selector, "item"), "target.tile.item");
  return makeChartTarget(
    id,
    rawGroup !== undefined
      ? { kind: "tile", group: assertIndexOrName(rawGroup, "target.tile.group"), item }
      : { kind: "tile", item },
    part,
    "target.tile",
  );
}

function treemapGroup(id: string, group: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "treemapGroup", group: assertIndexOrName(group, "target.treemapGroup.group") },
    part,
    "target.treemapGroup",
  );
}

function sankeyStage(id: string, stage: IndexOrName, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "sankeyStage", stage: assertIndexOrName(stage, "target.sankeyStage.stage") },
    part,
    "target.sankeyStage",
  );
}

function sankeyNode(
  id: string,
  nodeRef: string | SankeyNodeSelector,
  part?: ChartPart,
): TargetSelector {
  const normalized: SankeyNodeSelector =
    typeof nodeRef === "string"
      ? { nodeId: assertNonEmptyString(nodeRef, "target.sankeyNode.node") }
      : normalizeSankeyNodeSelector(nodeRef, "target.sankeyNode.node", new Set());
  return makeChartTarget(id, { kind: "sankeyNode", node: normalized }, part, "target.sankeyNode");
}

function sankeyLink(
  id: string,
  selector: { readonly sourceId: string; readonly targetId: string },
  part?: ChartPart,
): TargetSelector {
  assertObjectWithKeys(selector, SANKEY_LINK_INPUT_KEYS, "target.sankeyLink", "target.sankeyLink");
  return makeChartTarget(
    id,
    {
      kind: "sankeyLink",
      sourceId: assertNonEmptyString(
        getOwnProperty(selector, "sourceId"),
        "target.sankeyLink.sourceId",
      ),
      targetId: assertNonEmptyString(
        getOwnProperty(selector, "targetId"),
        "target.sankeyLink.targetId",
      ),
    },
    part,
    "target.sankeyLink",
  );
}

function sankeyPath(
  id: string,
  nodes: readonly (string | SankeyNodeSelector)[],
): Extract<TargetSelector, { readonly type: "sankeyPath" }> {
  const validId = assertNonEmptyString(id, "target.sankeyPath.id");
  const rawNodes = assertDenseArray(nodes, "target.sankeyPath.nodes");
  if (rawNodes.length < 2) {
    fail("sankeyPath `nodes` must contain at least 2 entries", "target.sankeyPath.nodes");
  }
  const seen = new Set<object>();
  const normalized: SankeyNodeSelector[] = [];
  for (let i = 0; i < rawNodes.length; i += 1) {
    const item = rawNodes[i];
    const itemPath = `target.sankeyPath.nodes[${i}]`;
    if (typeof item === "string") {
      normalized.push({ nodeId: assertNonEmptyString(item, itemPath) });
    } else {
      normalized.push(normalizeSankeyNodeSelector(item, itemPath, seen));
    }
  }
  return deepFreeze({ type: "sankeyPath", id: validId, nodes: normalized });
}

function mark(id: string, selector: ChartMarkSelector, part?: ChartPart): TargetSelector {
  return makeChartTarget(
    id,
    { kind: "mark", mark: normalizeChartMarkSelector(selector, "target.mark.mark", new Set()) },
    part,
    "target.mark",
  );
}

function tableHeaderRow(id: string, row: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableHeaderRow",
    id: assertNonEmptyString(id, "target.tableHeaderRow.id"),
    row: assertIndexOrName(row, "target.tableHeaderRow.row"),
  });
}

function tableBodyRow(id: string, row: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableBodyRow",
    id: assertNonEmptyString(id, "target.tableBodyRow.id"),
    row: assertIndexOrName(row, "target.tableBodyRow.row"),
  });
}

function tableColumn(id: string, column: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "tableColumn",
    id: assertNonEmptyString(id, "target.tableColumn.id"),
    column: assertIndexOrName(column, "target.tableColumn.column"),
  });
}

function tableCell(
  id: string,
  selector: {
    readonly row: IndexOrName;
    readonly column: IndexOrName;
    readonly section?: TableSection;
  },
): TargetSelector {
  const validId = assertNonEmptyString(id, "target.tableCell.id");
  assertObjectWithKeys(selector, TABLE_CELL_INPUT_KEYS, "target.tableCell", "target.tableCell");
  const rawSection = getOwnProperty(selector, "section");
  const row = assertIndexOrName(getOwnProperty(selector, "row"), "target.tableCell.row");
  const column = assertIndexOrName(getOwnProperty(selector, "column"), "target.tableCell.column");
  return deepFreeze(
    rawSection !== undefined
      ? {
          type: "tableCell",
          id: validId,
          section: assertEnumValue(rawSection, TABLE_SECTIONS, "target.tableCell.section"),
          row,
          column,
        }
      : {
          type: "tableCell",
          id: validId,
          row,
          column,
        },
  );
}

function listItem(id: string, item: IndexOrName): TargetSelector {
  return deepFreeze({
    type: "listItem",
    id: assertNonEmptyString(id, "target.listItem.id"),
    item: assertIndexOrName(item, "target.listItem.item"),
  });
}

function diagramAnchor(id: string, anchor: string): TargetSelector {
  return deepFreeze({
    type: "diagramAnchor",
    id: assertNonEmptyString(id, "target.diagramAnchor.id"),
    anchor: assertNonEmptyString(anchor, "target.diagramAnchor.anchor"),
  });
}

function diagramConnector(id: string, connector: DiagramConnectorSelector): TargetSelector {
  return deepFreeze({
    type: "diagramConnector",
    id: assertNonEmptyString(id, "target.diagramConnector.id"),
    connector: normalizeDiagramConnectorSelector(
      connector,
      "target.diagramConnector.connector",
      new Set(),
    ),
  });
}

function diagramBusBranch(
  id: string,
  connector: DiagramConnectorSelector,
  branch: IndexOrName,
): TargetSelector {
  return deepFreeze({
    type: "diagramBusBranch",
    id: assertNonEmptyString(id, "target.diagramBusBranch.id"),
    connector: normalizeDiagramConnectorSelector(
      connector,
      "target.diagramBusBranch.connector",
      new Set(),
    ),
    branch: assertIndexOrName(branch, "target.diagramBusBranch.branch"),
  });
}

function diagramConnectorLabel(
  id: string,
  selector: {
    readonly connector: DiagramConnectorSelector;
    readonly branch?: IndexOrName;
    readonly label: DiagramLabelSelector;
  },
): TargetSelector {
  const validId = assertNonEmptyString(id, "target.diagramConnectorLabel.id");
  assertObjectWithKeys(
    selector,
    DIAG_LABEL_INPUT_KEYS,
    "target.diagramConnectorLabel",
    "target.diagramConnectorLabel",
  );
  const seen = new Set<object>();
  const connector = normalizeDiagramConnectorSelector(
    getOwnProperty(selector, "connector"),
    "target.diagramConnectorLabel.connector",
    seen,
  );
  const rawBranch = getOwnProperty(selector, "branch");
  const label = normalizeDiagramLabelSelector(
    getOwnProperty(selector, "label"),
    "target.diagramConnectorLabel.label",
    seen,
  );
  return deepFreeze(
    rawBranch !== undefined
      ? {
          type: "diagramConnectorLabel",
          id: validId,
          connector,
          branch: assertIndexOrName(rawBranch, "target.diagramConnectorLabel.branch"),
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

function svgElement(id: string, elementId: string): TargetSelector {
  return deepFreeze({
    type: "svgElement",
    id: assertNonEmptyString(id, "target.svgElement.id"),
    elementId: assertNonEmptyString(elementId, "target.svgElement.elementId"),
  });
}

/** Frozen namespace of all 30 typed target-selector builders (zero string heuristics). */
export const target = Object.freeze({
  node,
  span,
  chartRole,
  bar,
  groupedBar,
  stackedSegment,
  stackCategory,
  bridgeStep,
  series,
  range,
  xyPoint,
  slice,
  donutCenter,
  tile,
  treemapGroup,
  sankeyStage,
  sankeyNode,
  sankeyLink,
  sankeyPath,
  mark,
  tableHeaderRow,
  tableBodyRow,
  tableColumn,
  tableCell,
  listItem,
  diagramAnchor,
  diagramConnector,
  diagramBusBranch,
  diagramConnectorLabel,
  svgElement,
});
