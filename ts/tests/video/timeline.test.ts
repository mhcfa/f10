import { describe, expect, it } from "vitest";

import type {
  ChartTarget,
  ChartTargets,
  DocumentTargets,
  NodeTargetInfo,
} from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline, buildCaptionCheckRequest } from "../../src/video/audit.js";
import {
  barTarget,
  chartRoleTarget,
  diagramBusBranchTarget,
  diagramConnectorTarget,
  groupedBarTarget,
  markTarget,
  nodeTarget,
  sankeyNodeTarget,
  sankeyStageTarget,
  scene,
  seriesTarget,
  stackCategoryTarget,
  stackedSegmentTarget,
  storyboard,
  tableBodyRowTarget,
  tileTarget,
  treemapGroupTarget,
} from "../../src/video/builders.js";
import { easeInOutCubic, easeOutCubic, lateFade, lerp } from "../../src/video/easing.js";
import { chartTargetKey, frameTargetKey } from "../../src/video/resolver.js";
import type { ChartPart, ChartRole, FrameState } from "../../src/video/runtime.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import type { StoryboardSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline.js";

const RECT = { x: 0, y: 0, width: 200, height: 100 };

function makeTimelineTargets(): DocumentTargets {
  const page1Nodes: NodeTargetInfo[] = [
    { id: "hero", kind: "box", astPath: "hero", rect: RECT },
    { id: "badge", kind: "box", astPath: "badge", rect: RECT },
    { id: "panel", kind: "box", astPath: "panel", rect: RECT },
    { id: "title", kind: "text", astPath: "title", rect: RECT },
    { id: "untargeted", kind: "text", astPath: "untargeted", rect: RECT },
    { id: "photo", kind: "image", astPath: "photo", rect: RECT },
    { id: "rule", kind: "rule", astPath: "rule", rect: RECT },
    { id: "lbl-edge", kind: "text", astPath: "lbl-edge", rect: RECT },
    {
      id: "cap-slot",
      kind: "box",
      astPath: "cap-slot",
      rect: { x: 0, y: 486, width: 960, height: 54 },
      textFillSlot: {
        innerRect: { x: 24, y: 492, width: 912, height: 42 },
        childId: "cap-text",
      },
    },
    {
      id: "cap-text",
      kind: "text",
      astPath: "cap-slot.child",
      rect: { x: 24, y: 492, width: 912, height: 42 },
    },
    {
      id: "vbars",
      kind: "chart",
      astPath: "vbars",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "timelineBars",
        categories: ["Q1", "Q2", "Q3", "Q4"],
        series: [],
        marks: [
          { markIndex: 0, kind: "growthArrow", label: "+24%" },
          { markIndex: 1, kind: "callout", label: "Peak" },
        ],
        targets: [
          {
            target: { kind: "bar", categoryIndex: 0 },
            label: "Q1",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 1 },
            label: "Q2",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 2 },
            label: "Q3",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 3 },
            label: "Q4",
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    {
      id: "hbars",
      kind: "chart",
      astPath: "hbars",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "horizontalBars",
        categories: ["North", "South"],
        series: [],
        marks: [],
        targets: [
          {
            target: { kind: "bar", categoryIndex: 0 },
            label: "North",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 1 },
            label: "South",
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    {
      id: "gbars",
      kind: "chart",
      astPath: "gbars",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "groupedBars",
        categories: ["Q1", "Q2"],
        series: ["Actual", "Plan"],
        marks: [],
        targets: [
          {
            target: { kind: "series", seriesIndex: 0 },
            label: "Actual",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "series", seriesIndex: 1 },
            label: "Plan",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 1 },
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 0 },
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 1 },
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    {
      id: "sbars",
      kind: "chart",
      astPath: "sbars",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "stackedTimelineBars",
        categories: ["Q1", "Q2"],
        series: ["Core", "Cloud"],
        marks: [],
        targets: [],
      },
    },
    {
      id: "bridge",
      kind: "chart",
      astPath: "bridge",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "varianceBridge",
        categories: ["Start", "Mix", "End"],
        series: [],
        marks: [],
        targets: [],
      },
    },
    {
      id: "lines",
      kind: "chart",
      astPath: "lines",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "multiScenarioLines",
        categories: ["2024", "2025"],
        series: ["Base", "Bull"],
        marks: [],
        targets: [],
      },
    },
    {
      id: "tbl",
      kind: "table",
      astPath: "tbl",
      rect: RECT,
      detail: {
        type: "table",
        headerRows: [{ index: 0, firstCellText: "Metric" }],
        bodyRows: [
          { index: 0, kind: "data", firstCellText: "Revenue" },
          { index: 1, kind: "data", firstCellText: "COGS" },
          { index: 2, kind: "total", firstCellText: "EBITDA" },
        ],
        columns: [{ index: 0, headerText: "Metric" }],
      },
    },
    {
      id: "lst",
      kind: "list",
      astPath: "lst",
      rect: RECT,
      detail: {
        type: "list",
        items: [
          { index: 0, depth: 0, text: "Item 1" },
          { index: 1, depth: 1, text: "Sub 1a" },
          { index: 2, depth: 0, text: "Item 2" },
        ],
      },
    },
    {
      id: "diag",
      kind: "diagram",
      astPath: "diag",
      rect: RECT,
      detail: {
        type: "diagram",
        connectors: [
          {
            kind: "edge",
            index: 0,
            fromAnchor: "a",
            toAnchor: "b",
            labels: [{ index: 0, elementId: "lbl-edge" }],
          },
          {
            kind: "bus",
            index: 1,
            fromAnchor: "hub",
            labels: [],
            branches: [
              { index: 0, toAnchor: "c1", labels: [] },
              { index: 1, toAnchor: "c2", labels: [] },
            ],
          },
        ],
      },
    },
  ];

  const page2Nodes: NodeTargetInfo[] = [
    { id: "p2-title", kind: "text", astPath: "p2-title", rect: RECT },
    {
      id: "cap-slot",
      kind: "box",
      astPath: "p2-cap-slot",
      rect: { x: 0, y: 486, width: 960, height: 54 },
      textFillSlot: {
        innerRect: { x: 24, y: 492, width: 912, height: 42 },
      },
    },
  ];

  return {
    pages: [
      { page: 1, pageId: "p1", size: { width: 960, height: 540 }, nodes: page1Nodes },
      { page: 2, pageId: "p2", size: { width: 960, height: 540 }, nodes: page2Nodes },
    ],
  };
}

function assertNoDuplicateOverrideTargets(state: FrameState): void {
  const seen = new Set<string>();
  for (const ov of state.overrides ?? []) {
    const k = frameTargetKey(ov.target);
    expect(seen.has(k)).toBe(false);
    seen.add(k);
  }
}

function expectInvalidValue(fn: () => unknown): void {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(F10Error);
  if (isF10Error(caught)) {
    expect(caught.code).toBe("INVALID_VALUE");
  }
}

const ALL_CHART_PARTS: readonly ChartPart[] = [
  "shape",
  "stroke",
  "connector",
  "marker",
  "arrowhead",
  "leader",
  "label",
  "backdrop",
];

/** Exact TypeScript simulation of Rust's `resolve_chart_tag_override` (`chart.rs:464-504`). */
function rustResolveChartOpacity(
  state: FrameState,
  chartId: string,
  chart: ChartTargets,
  tag:
    | { readonly kind: "chrome" }
    | { readonly kind: "target"; readonly target: ChartTarget; readonly part: ChartPart },
): number {
  const roleOps = new Map<ChartRole, number>();
  const wholeOps = new Map<string, number>();
  const partOps = new Map<string, number>();

  for (const ov of state.overrides ?? []) {
    if (ov.opacity === undefined) {
      continue;
    }
    if (ov.target.type === "chartRole" && ov.target.id === chartId) {
      roleOps.set(ov.target.role, ov.opacity);
    } else if (ov.target.type === "chart" && ov.target.id === chartId) {
      const tk = chartTargetKey(ov.target.target);
      if (ov.target.part === undefined) {
        wholeOps.set(tk, ov.opacity);
      } else {
        partOps.set(`${tk}:${ov.target.part}`, ov.opacity);
      }
    }
  }

  if (tag.kind === "chrome") {
    return roleOps.get("chrome") ?? 1;
  }

  const role: ChartRole = tag.target.kind === "mark" ? "mark" : "data";
  let opacity = roleOps.get(role) ?? 1;

  const containers: ChartTarget[] = [];
  switch (tag.target.kind) {
    case "groupedBar":
    case "xyPoint":
      containers.push({ kind: "series", seriesIndex: tag.target.seriesIndex });
      break;
    case "stackedSegment":
      containers.push(
        { kind: "series", seriesIndex: tag.target.seriesIndex },
        { kind: "stackCategory", categoryIndex: tag.target.categoryIndex },
      );
      break;
    case "tile":
      if (tag.target.groupIndex !== undefined) {
        containers.push({ kind: "treemapGroup", groupIndex: tag.target.groupIndex });
      }
      break;
    case "sankeyNode": {
      const { nodeId } = tag.target;
      const st = chart.sankeyStages?.find((s) => s.nodeIds.includes(nodeId));
      if (st !== undefined) {
        containers.push({ kind: "sankeyStage", stageIndex: st.stageIndex });
      }
      break;
    }
    case "bar":
    case "stackCategory":
    case "bridgeStep":
    case "series":
    case "range":
    case "slice":
    case "donutCenter":
    case "treemapGroup":
    case "sankeyStage":
    case "sankeyLink":
    case "mark":
      break;
  }

  // Tier 2: Container ChartTarget with part: None
  for (const c of containers) {
    const v = wholeOps.get(chartTargetKey(c));
    if (v !== undefined) {
      opacity = v;
    }
  }
  // Tier 3: Container ChartTarget with part: Some(part)
  for (const c of containers) {
    const v = partOps.get(`${chartTargetKey(c)}:${tag.part}`);
    if (v !== undefined) {
      opacity = v;
    }
  }
  // Tier 4: Exact ChartTarget with part: None
  const wv = wholeOps.get(chartTargetKey(tag.target));
  if (wv !== undefined) {
    opacity = wv;
  }
  // Tier 5: Exact ChartTarget with part: Some(part)
  const pv = partOps.get(`${chartTargetKey(tag.target)}:${tag.part}`);
  if (pv !== undefined) {
    opacity = pv;
  }
  return opacity;
}

function crossFadeWeightsAt(t: number): { readonly wOut: number; readonly wIn: number } {
  if (t <= 1.0) {
    return { wOut: 1, wIn: 0 };
  }
  if (t >= 1.4) {
    return { wOut: 0, wIn: 1 };
  }
  const wIn = easeInOutCubic((t - 1.0) / 0.4);
  return { wOut: 1 - wIn, wIn };
}

function delayedEntranceFactorAt(t: number): number {
  if (t < 0.2) {
    return 0;
  }
  if (t >= 1.0) {
    return 1;
  }
  return easeOutCubic((t - 0.2) / 0.8);
}

function stackedSeriesGrowEntranceAt(t: number, target: ChartTarget, part: ChartPart): number {
  const s1Start = 0.6;
  const s1End = 1.4;
  const finalFade =
    t < s1Start ? 0 : t >= s1End ? 1 : lateFade((t - s1Start) / (s1End - s1Start), 0.6, 1.0);
  if (target.kind === "stackCategory") {
    return part === "stroke" || part === "label" || part === "backdrop" ? finalFade : 1;
  }
  if (target.kind === "stackedSegment") {
    if (target.seriesIndex === 1 && t < s1Start) {
      return 0;
    }
    if (part === "stroke" || part === "label" || part === "backdrop") {
      return finalFade;
    }
    return 1;
  }
  return 1;
}

describe("scene-entry visibility, 14-action FrameState emission & resting identity (Scenario 5)", () => {
  const targets = makeTimelineTargets();

  it("hides entrance targets at scene entry, emits exact vertical/horizontal growBars, merges concurrent actions without duplicates, and hits exact {} at rest", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [
                { effect: "reveal", target: nodeTarget("hero"), delaySec: 0.2, durationSec: 0.4 },
                { effect: "pulse", target: nodeTarget("hero"), delaySec: 0.2, durationSec: 0.4 },
                { effect: "popIn", target: nodeTarget("badge"), delaySec: 0.1, durationSec: 0.4 },
                { effect: "wipe", target: nodeTarget("panel"), delaySec: 0.1, durationSec: 0.4 },
                {
                  effect: "typewriter",
                  target: nodeTarget("title"),
                  cursor: true,
                  delaySec: 0.1,
                  durationSec: 0.5,
                },
                {
                  effect: "growBars",
                  target: nodeTarget("vbars"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "growBars",
                  target: nodeTarget("hbars"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "stepBridge",
                  target: nodeTarget("bridge"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "drawLine",
                  target: nodeTarget("lines"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "drawLine",
                  target: markTarget("vbars", 0),
                  arrowhead: "hidden",
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "drawLine",
                  target: markTarget("vbars", 1),
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "drawConnector",
                  target: nodeTarget("diag"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: nodeTarget("tbl"),
                  delaySec: 0.1,
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: nodeTarget("lst"),
                  groupSubtrees: true,
                  delaySec: 0.1,
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "emphasisBox",
                  target: nodeTarget("untargeted"),
                  delaySec: 0.2,
                  rampInSec: 0.1,
                  releaseDurationSec: 0.1,
                },
              ],
            },
            {
              id: "b1",
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [],
            },
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 20 },
    });

    // Frame 0 (t = 0): all entrance targets hidden (opacity 0), untargeted NOT hidden, emphasisBox omitted at w === 0
    const f0 = timeline.stateAt(0);
    expect(f0.type).toBe("frame");
    if (f0.type === "frame") {
      assertNoDuplicateOverrideTargets(f0.state);
      const map0 = new Map((f0.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(map0.get(frameTargetKey({ type: "node", id: "hero" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "badge" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "title" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "lbl-edge" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "untargeted" }))).toBeUndefined();
      expect(f0.state.emphasisBoxes).toBeUndefined();
    }

    // Mid-entrance frame (t = 0.25s = frame 5): verify vertical scaleY vs horizontal scaleX, baseline anchor, label lateFade, and merged reveal+pulse on hero
    const f5 = timeline.stateAt(5);
    expect(f5.type).toBe("frame");
    if (f5.type === "frame") {
      assertNoDuplicateOverrideTargets(f5.state);
      const map5 = new Map((f5.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));

      // Vertical bar uses scaleY with baseline anchor; label is still 0 before u = 0.6
      const vbar0Shape = map5.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "bar", categoryIndex: 0 },
          part: "shape",
        }),
      );
      expect(vbar0Shape?.transform?.scaleY).toBeGreaterThan(0);
      expect(vbar0Shape?.transform?.scaleX).toBeUndefined();
      expect(vbar0Shape?.transform?.anchor).toEqual({ type: "baseline" });
      const vbar0Label = map5.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "bar", categoryIndex: 0 },
          part: "label",
        }),
      );
      expect(vbar0Label?.opacity).toBe(0);

      // Horizontal bar uses scaleX with baseline anchor
      const hbar0Shape = map5.get(
        frameTargetKey({
          type: "chart",
          id: "hbars",
          target: { kind: "bar", categoryIndex: 0 },
          part: "shape",
        }),
      );
      expect(hbar0Shape?.transform?.scaleX).toBeGreaterThan(0);
      expect(hbar0Shape?.transform?.scaleY).toBeUndefined();
      expect(hbar0Shape?.transform?.anchor).toEqual({ type: "baseline" });

      // Hero merges reveal (opacity + translateY) and pulse (scaleX/scaleY) into ONE override
      const heroOv = map5.get(frameTargetKey({ type: "node", id: "hero" }));
      expect(heroOv?.opacity).toBeGreaterThan(0);
      expect(heroOv?.transform?.translateY).toBeGreaterThan(0);
      expect(heroOv?.transform?.scaleX).toBeGreaterThan(1);

      // Typewriter active with cursor
      const titleOv = map5.get(frameTargetKey({ type: "node", id: "title" }));
      expect(titleOv?.textReveal?.cutoff.type).toBe("progress");
      expect(titleOv?.textReveal?.cursor).toEqual({});

      // Callout drawLine emits strokeReveal on leader
      const calloutLeader = map5.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "mark", markIndex: 1 },
          part: "leader",
        }),
      );
      expect(calloutLeader?.strokeReveal).toBeDefined();

      // Bus connector defaults to perSubpath while edge defaults to sequential
      const edgeOv = map5.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }));
      const busOv = map5.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 1 }));
      expect(edgeOv?.strokeReveal?.mode).toBe("sequential");
      expect(busOv?.strokeReveal?.mode).toBe("perSubpath");
    }

    // Late entrance frame (t = 0.45s = frame 9): bar 0 label late-fading in (u = 0.875 in [0.6, 1.0])
    const f9 = timeline.stateAt(9);
    expect(f9.type).toBe("frame");
    if (f9.type === "frame") {
      const map9 = new Map((f9.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const vbar0Label = map9.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "bar", categoryIndex: 0 },
          part: "label",
        }),
      );
      expect(vbar0Label?.opacity).toBeGreaterThan(0);
      expect(vbar0Label?.opacity).toBeLessThan(1);
    }

    // Resting frame in beat 1 after emphasisBox release (t = 2.0s = frame 40): exact `{}`!
    const f40 = timeline.stateAt(40);
    expect(f40.type).toBe("frame");
    if (f40.type === "frame") {
      expect(f40.state).toEqual({});
    }
  });

  it("holds stacked-bar StackCategory separators/totals until final series under growBars order: series, and interpolates kenBurns continuously", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("sbars"),
                  order: "series",
                  staggerSec: 0.5,
                  durationSec: 0.5,
                },
                {
                  effect: "kenBurns",
                  target: nodeTarget("photo"),
                  fromScale: 1.0,
                  toScale: 1.1,
                  fromPanX: -5,
                  toPanX: 5,
                  delaySec: 0.5,
                  durationSec: 1.0,
                },
              ],
            },
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });

    // At t = 0.2s (frame 2): Series 0 is growing, Series 1 hasn't started -> StackCategory stroke/label/backdrop MUST be 0
    const f2 = timeline.stateAt(2);
    expect(f2.type).toBe("frame");
    if (f2.type === "frame") {
      const m = new Map((f2.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackCategory", categoryIndex: 0 },
            part: "stroke",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackCategory", categoryIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
      // kenBurns holds fromScale/fromPanX before tStart (0.5s)
      expect(m.get(frameTargetKey({ type: "node", id: "photo" }))?.imageTransform).toEqual({
        scale: 1,
        panX: -5,
        panY: 0,
      });
    }

    // At t = 1.0s (frame 10): kenBurns midpoint (scale 1.05, panX 0); stacked bars finished
    const f10 = timeline.stateAt(10);
    expect(f10.type).toBe("frame");
    if (f10.type === "frame") {
      const m = new Map((f10.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "node", id: "photo" }))?.imageTransform?.scale,
      ).toBeCloseTo(1.05, 12);
      expect(
        m.get(frameTargetKey({ type: "node", id: "photo" }))?.imageTransform?.panX,
      ).toBeCloseTo(0, 12);
    }

    // At t = 1.8s (frame 18): kenBurns holds toScale/toPanX after tEnd (1.5s)
    const f18 = timeline.stateAt(18);
    expect(f18.type).toBe("frame");
    if (f18.type === "frame") {
      const m = new Map((f18.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m.get(frameTargetKey({ type: "node", id: "photo" }))?.imageTransform).toEqual({
        scale: 1.1,
        panX: 5,
        panY: 0,
      });
    }
  });
});

describe("zero-flash spotlight cross-fade & container opacity models (Scenario 6)", () => {
  const targets = makeTimelineTargets();

  it("cross-fades consecutive chart highlights and table focusRows without flashing siblings toward 1.0, keeping un-entered siblings at 0 and headers/chrome at 1", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                  rampInSec: 0.2,
                  releaseDurationSec: 0.25,
                },
                {
                  effect: "focusRow",
                  target: tableBodyRowTarget("tbl", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                  rampInSec: 0.2,
                  releaseDurationSec: 0.25,
                },
              ],
            },
            {
              id: "b1",
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 3),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                  rampInSec: 0.2,
                  releaseDurationSec: 0.25,
                },
                {
                  effect: "focusRow",
                  target: tableBodyRowTarget("tbl", 2),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                  rampInSec: 0.2,
                  releaseDurationSec: 0.25,
                },
                // Keep bar 2 un-entered until beat 2!
              ],
            },
            {
              id: "b2",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [{ effect: "reveal", target: barTarget("vbars", 2), durationSec: 0.2 }],
            },
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 20 },
    });

    // Cross-fade window is [1.0, 1.25] => frames 20..25
    let prevBar0 = 1.0;
    let prevBar3 = 0.25;
    for (let f = 20; f <= 25; f += 1) {
      const unit = timeline.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type !== "frame") {
        continue;
      }
      assertNoDuplicateOverrideTargets(unit.state);
      const m = new Map((unit.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));

      // Sibling chart data opacity stays CONSTANT at 0.25 (ZERO flash toward 1.0!)
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(0.25, 12);
      // Chrome untouched (no override => 1.0)
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "chrome" })),
      ).toBeUndefined();
      // Un-entered bar 2 stays strictly at 0.0
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 2 } }),
        )?.opacity,
      ).toBe(0);

      // Bar 0 fades 1.0 -> 0.25, Bar 3 brightens 0.25 -> 1.0
      const opBar0 =
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 0 } }),
        )?.opacity ?? 0.25;
      const opBar3 =
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 3 } }),
        )?.opacity ?? 0.25;
      expect(opBar0).toBeLessThanOrEqual(prevBar0 + 1e-12);
      expect(opBar3).toBeGreaterThanOrEqual(prevBar3 - 1e-12);
      prevBar0 = opBar0;
      prevBar3 = opBar3;

      // Table sibling body row 1 stays CONSTANT at 0.25 (zero flash!), header row 0 untouched (1.0)
      expect(
        m.get(frameTargetKey({ type: "tableBodyRow", id: "tbl", index: 1 }))?.opacity,
      ).toBeCloseTo(0.25, 12);
      expect(
        m.get(frameTargetKey({ type: "tableHeaderRow", id: "tbl", index: 0 })),
      ).toBeUndefined();
    }
    expect(prevBar0).toBeCloseTo(0.25, 12);
    expect(prevBar3).toBeCloseTo(1.0, 12);

    // Final resting frame of scene (after beat 1 released and beat 2 finished): exact `{}`!
    const last = timeline.stateAt(timeline.totalFrames - 1);
    expect(last.type).toBe("frame");
    if (last.type === "frame") {
      expect(last.state).toEqual({});
    }
  });

  it("keeps shared leaves at 1.0 during Series <-> GroupedBar cross-fade and preserves parent bus opacity during diagramBusBranch highlight", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: seriesTarget("gbars", 0),
                  dimOpacity: 0.2,
                  releaseDurationSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: diagramBusBranchTarget("diag", 1, 0),
                  dimOpacity: 0.2,
                  until: "sceneEnd",
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.2,
                  releaseDurationSec: 0.2,
                },
              ],
            },
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 20 },
    });

    // Mid-crossfade at t = 1.1s (frame 22): shared leaf GroupedBar(0, 0) MUST stay 1.0!
    const f22 = timeline.stateAt(22);
    expect(f22.type).toBe("frame");
    if (f22.type === "frame") {
      const m = new Map((f22.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
          }),
        )?.opacity,
      ).toBe(1);
      // Diagram bus 1 parent connector is un-dimmed (omitted => 1.0), edge 0 is dimmed (0.2), sibling branch 1 is dimmed (0.2)
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 1 })),
      ).toBeUndefined();
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }))?.opacity,
      ).toBeCloseTo(0.2, 12);
      expect(
        m.get(
          frameTargetKey({
            type: "diagramBusBranch",
            id: "diag",
            connectorIndex: 1,
            branchIndex: 1,
          }),
        )?.opacity,
      ).toBeCloseTo(0.2, 12);
      expect(
        m.get(
          frameTargetKey({
            type: "diagramBusBranch",
            id: "diag",
            connectorIndex: 1,
            branchIndex: 0,
          }),
        ),
      ).toBeUndefined();
      // Edge 0's named label is dimmed via canonical Node target
      expect(m.get(frameTargetKey({ type: "node", id: "lbl-edge" }))?.opacity).toBeCloseTo(0.2, 12);
    }

    // Verify highlight on diagram connector also works cleanly
    const sb2 = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1,
              pauseAfter: 0.5,
              actions: [{ effect: "highlight", target: diagramConnectorTarget("diag", 0) }],
            },
          ],
        }),
      ],
    });
    const tl2 = solveVideoTimeline({
      storyboard: sb2,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });
    expect(tl2.totalFrames).toBe(15);
  });

  it("never dips spotlighted targets below 1.0 during ramp-in/release (single or same-beat dual highlight) and smoothly interpolates differing dimOpacity", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 0),
                  dimOpacity: 0.2,
                  rampInSec: 0.4,
                  releaseDurationSec: 0.4,
                },
                {
                  effect: "highlight",
                  target: barTarget("vbars", 1),
                  dimOpacity: 0.2,
                  rampInSec: 0.4,
                  releaseDurationSec: 0.4,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 3),
                  dimOpacity: 0.4,
                  rampInSec: 0.4,
                  releaseDurationSec: 0.4,
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 20 },
    });

    // Mid-ramp-in of beat 0 (t = 0.2s = frame 4): BOTH Bar 0 and Bar 1 MUST stay strictly 1.0 while siblings dim to 0.6
    const f4 = tl.stateAt(4);
    expect(f4.type).toBe("frame");
    if (f4.type === "frame") {
      const m = new Map((f4.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(0.6, 12);
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 0 } }),
        )?.opacity,
      ).toBe(1);
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 1 } }),
        )?.opacity,
      ).toBe(1);
    }

    // Mid-crossfade between dimOpacity 0.20 and 0.40 (t = 1.2s = frame 24): ChartRole::Data interpolates smoothly to 0.30!
    const f24 = tl.stateAt(24);
    expect(f24.type).toBe("frame");
    if (f24.type === "frame") {
      const m = new Map((f24.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(0.3, 12);
    }

    // Mid-release of final beat (t = 2.2s = frame 44): Bar 3 MUST stay strictly 1.0 while siblings brighten back to 0.7!
    const f44 = tl.stateAt(44);
    expect(f44.type).toBe("frame");
    if (f44.type === "frame") {
      const m = new Map((f44.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(0.7, 12);
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 3 } }),
        )?.opacity,
      ).toBe(1);
    }
  });

  it("modulates chart reveal/popIn by active highlight without flashing above dimOpacity, popping spotlighted descendants, or double-multiplying", () => {
    // 1. reveal(bar 1) & popIn(bar 2) during highlight(bar 0) + cross-fading reveal(bar 3) during highlight(bar 3)
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 0),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  releaseDurationSec: 0.4,
                  until: "nextBeat",
                },
                {
                  effect: "reveal",
                  target: barTarget("vbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.6,
                },
                {
                  effect: "popIn",
                  target: barTarget("vbars", 2),
                  delaySec: 0.2,
                  durationSec: 0.6,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "highlight",
                  target: barTarget("vbars", 3),
                  dimOpacity: 0.25,
                  rampInSec: 0.4,
                  releaseDurationSec: 0.2,
                  until: "sceneEnd",
                },
                {
                  effect: "reveal",
                  target: barTarget("vbars", 3),
                  from: "none",
                  delaySec: 0,
                  durationSec: 0.4,
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });

    // At t = 0.5s (frame 5): u = (0.5 - 0.2) / 0.6 = 0.5, e = easeOutCubic(0.5) = 0.875.
    // Non-spotlighted bar 1 (reveal) and bar 2 (popIn) MUST be e * 0.25 = 0.21875 (never > 0.25!).
    const f5 = tl.stateAt(5);
    expect(f5.type).toBe("frame");
    if (f5.type === "frame") {
      assertNoDuplicateOverrideTargets(f5.state);
      const m = new Map((f5.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedOp = easeOutCubic(0.5) * 0.25;
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 1 } }),
        )?.opacity,
      ).toBeCloseTo(expectedOp, 12);
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 2 } }),
        )?.opacity,
      ).toBeCloseTo(expectedOp, 12);
    }

    // At t = 1.2s (frame 12): mid-crossfade between highlight(bar 0) and highlight(bar 3) over [1.0, 1.4].
    // Cross-fade attention opacity of bar 3 is lerp(0.25, 1.0, 0.5) = 0.625.
    // reveal(bar 3) is at u = 0.5 -> e = 0.875. Exact opacity MUST be 0.875 * 0.625 (NOT 0.875 * 0.625^2!).
    const f12 = tl.stateAt(12);
    expect(f12.type).toBe("frame");
    if (f12.type === "frame") {
      assertNoDuplicateOverrideTargets(f12.state);
      const m = new Map((f12.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedBar3 = easeOutCubic(0.5) * 0.625;
      expect(
        m.get(
          frameTargetKey({ type: "chart", id: "vbars", target: { kind: "bar", categoryIndex: 3 } }),
        )?.opacity,
      ).toBeCloseTo(expectedBar3, 12);
    }

    // 2. reveal(series 0) + highlight(groupedBar(0, 0)): leaf MUST stay e * 1.0, sibling series 0 MUST stay e * 0.25!
    const sbGrouped = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: seriesTarget("gbars", 0),
                  from: "none",
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlGrouped = solveVideoTimeline({
      storyboard: sbGrouped,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });

    // At t = 0.2s (frame 2): u = 0.25, e = easeOutCubic(0.25) = 0.578125
    const fg2 = tlGrouped.stateAt(2);
    expect(fg2.type).toBe("frame");
    if (fg2.type === "frame") {
      assertNoDuplicateOverrideTargets(fg2.state);
      const m = new Map((fg2.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const e = easeOutCubic(0.25);
      // Series 0 (governing un-spotlighted sibling groupedBar(1, 0)) MUST be e * 0.25 (never > 0.25)
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "series", seriesIndex: 0 },
          }),
        )?.opacity,
      ).toBeCloseTo(e * 0.25, 12);
      // Spotlighted leaf groupedBar(0, 0) MUST be e * 1.0 (never popped to 1.0 mid-fade!)
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
          }),
        )?.opacity,
      ).toBeCloseTo(e, 12);
    }
  });

  it("emits Tier 4 stackedSegment opacity 0 when highlighting stackCategory while a series is un-entered under growBars order: series", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("sbars"),
                  order: "series",
                  staggerSec: 1.0,
                  durationSec: 0.5,
                },
                {
                  effect: "highlight",
                  target: stackCategoryTarget("sbars", 0),
                  dimOpacity: 0.25,
                  delaySec: 0.5,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });

    // At t = 0.6s (frame 6): Series 0 finished, Series 1 is un-entered (< 1.0s), stackCategory 0 is highlighted (1.0).
    // Tier 4 stackedSegment(0, 1) MUST be explicitly emitted with opacity: 0 to dominate Tier 2 stackCategory(0)!
    const f6 = tl.stateAt(6);
    expect(f6.type).toBe("frame");
    if (f6.type === "frame") {
      assertNoDuplicateOverrideTargets(f6.state);
      const m = new Map((f6.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackCategory", categoryIndex: 0 },
          }),
        )?.opacity,
      ).toBe(1);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "series", seriesIndex: 1 },
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 1 },
          }),
        )?.opacity,
      ).toBe(0);
      // Already-entered series 0 segment in category 0 MUST NOT be zeroed
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 0 },
          }),
        ),
      ).toBeUndefined();
    }

    // At t = 1.6s (frame 16): Series 1 has finished entering -> Tier 4 zero override is gone
    const f16 = tl.stateAt(16);
    expect(f16.type).toBe("frame");
    if (f16.type === "frame") {
      const m = new Map((f16.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sbars",
            target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 1 },
          }),
        ),
      ).toBeUndefined();
    }
  });

  it("enforces unified 5-tier chart entrance protection for ancestor part-scoped entrances and symmetric orthogonal Series <-> StackCategory spotlights", () => {
    const video = { widthPx: 1280, heightPx: 720, fps: 10 };

    // Case 1: growBars(order: "series") + highlight(groupedBar(0, 0)):
    // Tier 5 label/backdrop overrides block premature label leak at u < 0.6 and smoothly fade over [0.6, 1.0].
    const sbCase1 = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.4,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("gbars"),
                  order: "series",
                  durationSec: 0.8,
                  staggerSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  releaseDurationSec: 0.2,
                  until: "nextBeat",
                },
              ],
            },
            { durationSec: 0, pauseAfter: 0.4 },
          ],
        }),
      ],
    });
    const tlCase1 = solveVideoTimeline({ storyboard: sbCase1, targets, video });
    // t = 0.2s (u = 0.25 < 0.6): Tier 5 label & backdrop MUST be 0 (no premature label leak through Tier 4)
    const c1Early = tlCase1.stateAt(2);
    expect(c1Early.type).toBe("frame");
    if (c1Early.type === "frame") {
      assertNoDuplicateOverrideTargets(c1Early.state);
      const m = new Map((c1Early.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
          }),
        )?.opacity,
      ).toBe(1);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
    }
    // t = 0.6s (u = 0.75 -> lateFade = 0.375): Tier 5 label smoothly fades at 1.0 * 0.375
    const c1Late = tlCase1.stateAt(6);
    expect(c1Late.type).toBe("frame");
    if (c1Late.type === "frame") {
      assertNoDuplicateOverrideTargets(c1Late.state);
      const m = new Map((c1Late.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedFade = lateFade(0.75, 0.6, 1.0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBeCloseTo(expectedFade, 12);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "series", seriesIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBeCloseTo(expectedFade * 0.25, 12);
    }
    // t = 1.2s (entrance done, spotlight still active): no spurious Tier 5 label/backdrop overrides
    const c1Done = tlCase1.stateAt(12);
    expect(c1Done.type).toBe("frame");
    if (c1Done.type === "frame") {
      const m = new Map((c1Done.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "label",
          }),
        ),
      ).toBeUndefined();
    }
    // Final resting frame after spotlight release: exact `{}`
    const c1Rest = tlCase1.stateAt(tlCase1.totalFrames - 1);
    expect(c1Rest.type).toBe("frame");
    if (c1Rest.type === "frame") {
      expect(c1Rest.state).toEqual({});
    }

    // Case 2: reveal(series(0), part: "shape", delaySec: 0.5) + highlight(groupedBar(0, 0)):
    // Tier 5 (groupedBar(0, 0), "shape") blocks Tier 4 leak at t = 0.2s and modulates mid-entrance.
    const sbCase2 = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: seriesTarget("gbars", 0, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlCase2 = solveVideoTimeline({ storyboard: sbCase2, targets, video });
    const c2Unentered = tlCase2.stateAt(2); // t = 0.2s
    const c2Mid = tlCase2.stateAt(7); // t = 0.7s (u = 0.25)
    const c2Done = tlCase2.stateAt(15); // t = 1.5s
    if (c2Unentered.type === "frame" && c2Mid.type === "frame" && c2Done.type === "frame") {
      assertNoDuplicateOverrideTargets(c2Unentered.state);
      assertNoDuplicateOverrideTargets(c2Mid.state);
      const mUn = new Map(
        (c2Unentered.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(
        mUn.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "shape",
          }),
        )?.opacity,
      ).toBe(0);

      const mMid = new Map((c2Mid.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const e = easeOutCubic(0.25);
      expect(
        mMid.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "series", seriesIndex: 0 },
            part: "shape",
          }),
        )?.opacity,
      ).toBeCloseTo(e * 0.25, 12);
      expect(
        mMid.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "shape",
          }),
        )?.opacity,
      ).toBeCloseTo(e, 12);

      const mDone = new Map(
        (c2Done.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(
        mDone.get(
          frameTargetKey({
            type: "chart",
            id: "gbars",
            target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
            part: "shape",
          }),
        ),
      ).toBeUndefined();
    }

    // Case 3a: reveal(stackCategory(1), delaySec: 0.2, durationSec: 0.8) + highlight(series(0), dimOpacity: 0.25):
    // Tier 4 stackedSegment(1, 0) smoothly tracks easeOutCubic(u) * 1.0 instead of Tier 2b's 0.25x crush / 4x jump.
    const sbCase3a = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: stackCategoryTarget("sbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("sbars", 0),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlCase3a = solveVideoTimeline({ storyboard: sbCase3a, targets, video });
    const c3aUn = tlCase3a.stateAt(1); // t = 0.1s
    const c3aMid1 = tlCase3a.stateAt(4); // t = 0.4s (u = 0.25)
    const c3aMid2 = tlCase3a.stateAt(6); // t = 0.6s (u = 0.5)
    const c3aNearEnd = tlCase3a.stateAt(9); // t = 0.9s (u = 0.875)
    const c3aDone = tlCase3a.stateAt(15); // t = 1.5s
    if (
      c3aUn.type === "frame" &&
      c3aMid1.type === "frame" &&
      c3aMid2.type === "frame" &&
      c3aNearEnd.type === "frame" &&
      c3aDone.type === "frame"
    ) {
      assertNoDuplicateOverrideTargets(c3aUn.state);
      assertNoDuplicateOverrideTargets(c3aMid1.state);
      assertNoDuplicateOverrideTargets(c3aNearEnd.state);
      const seg10Key = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 0 },
      });
      const seg00Key = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 0 },
      });
      const cat1Key = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackCategory", categoryIndex: 1 },
      });

      const mUn = new Map((c3aUn.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      // Tier 2b stackCategory(1) === 0 already dominates Tier 2a series(0) === 1.0 in Rust, so
      // minimal 5-tier emission omits a redundant Tier 4 zero override on stackedSegment(1, 0).
      expect(mUn.get(cat1Key)?.opacity).toBe(0);
      expect(mUn.get(seg10Key)).toBeUndefined();
      expect(mUn.get(seg00Key)).toBeUndefined();

      for (const [frame, u] of [
        [c3aMid1, 0.25],
        [c3aMid2, 0.5],
        [c3aNearEnd, 0.875],
      ] as const) {
        const m = new Map((frame.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
        const e = easeOutCubic(u);
        expect(m.get(cat1Key)?.opacity).toBeCloseTo(e * 0.25, 12);
        expect(m.get(seg10Key)?.opacity).toBeCloseTo(e, 12);
        expect(m.get(seg00Key)).toBeUndefined();
      }

      const mDone = new Map(
        (c3aDone.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(mDone.get(seg10Key)).toBeUndefined();
    }

    // Case 3b: reveal(stackCategory(1)) un-entered + highlight(series(0), part: "shape"):
    // Tier 5 (stackedSegment(1, 0), "shape") === 0 blocks Tier 3a (series(0), "shape") === 1 leak.
    const sbCase3b = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: stackCategoryTarget("sbars", 1),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlCase3b = solveVideoTimeline({ storyboard: sbCase3b, targets, video });
    const c3bUn = tlCase3b.stateAt(2); // t = 0.2s
    const c3bDone = tlCase3b.stateAt(15); // t = 1.5s
    if (c3bUn.type === "frame" && c3bDone.type === "frame") {
      assertNoDuplicateOverrideTargets(c3bUn.state);
      const seg10ShapeKey = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 0 },
        part: "shape",
      });
      const seg00ShapeKey = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 0 },
        part: "shape",
      });
      const mUn = new Map((c3bUn.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(mUn.get(seg10ShapeKey)?.opacity).toBe(0);
      expect(mUn.get(seg00ShapeKey)).toBeUndefined();

      const mDone = new Map(
        (c3bDone.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(mDone.get(seg10ShapeKey)).toBeUndefined();
    }

    // Case 4: reveal(series(1), part: "shape", delaySec: 0.5) + highlight(stackCategory(0), part: "shape"):
    // Tier 5 (stackedSegment(0, 1), "shape") === 0 blocks Tier 3b (stackCategory(0), "shape") === 1 leak.
    const sbCase4 = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: seriesTarget("sbars", 1, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: stackCategoryTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlCase4 = solveVideoTimeline({ storyboard: sbCase4, targets, video });
    const c4Un = tlCase4.stateAt(2); // t = 0.2s
    const c4Mid = tlCase4.stateAt(7); // t = 0.7s (u = 0.25)
    const c4Done = tlCase4.stateAt(15); // t = 1.5s
    if (c4Un.type === "frame" && c4Mid.type === "frame" && c4Done.type === "frame") {
      assertNoDuplicateOverrideTargets(c4Un.state);
      assertNoDuplicateOverrideTargets(c4Mid.state);
      const seg01ShapeKey = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 1 },
        part: "shape",
      });
      const seg00ShapeKey = frameTargetKey({
        type: "chart",
        id: "sbars",
        target: { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 0 },
        part: "shape",
      });

      const mUn = new Map((c4Un.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(mUn.get(seg01ShapeKey)?.opacity).toBe(0);
      expect(mUn.get(seg00ShapeKey)).toBeUndefined();

      const mMid = new Map((c4Mid.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(mMid.get(seg01ShapeKey)?.opacity).toBeCloseTo(easeOutCubic(0.25), 12);

      const mDone = new Map(
        (c4Done.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(mDone.get(seg01ShapeKey)).toBeUndefined();
    }
  });

  it("satisfies mathematical 5-tier Rust opacity equivalence across part-scoped cross-fades, leaf entrances under part spotlights, and stacked growBars", () => {
    const gbarsChart: ChartTargets = {
      preset: "groupedBars",
      categories: ["Q1", "Q2"],
      series: ["Actual", "Plan"],
      marks: [],
      targets: [
        {
          target: { kind: "series", seriesIndex: 0 },
          label: "Actual",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "series", seriesIndex: 1 },
          label: "Plan",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 1 },
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 0 },
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 1 },
          hasShape: true,
          hasLabel: true,
        },
      ],
    };
    const sbarsChart: ChartTargets = {
      preset: "stackedTimelineBars",
      categories: ["Q1", "Q2"],
      series: ["Core", "Cloud"],
      marks: [],
      targets: [],
    };
    const treemapChart: ChartTargets = {
      preset: "groupedTreemap",
      categories: [],
      series: ["G0", "G1"],
      marks: [],
      targets: [
        {
          target: { kind: "treemapGroup", groupIndex: 0 },
          label: "G0",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "treemapGroup", groupIndex: 1 },
          label: "G1",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
          label: "T00",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "tile", groupIndex: 0, itemIndex: 1 },
          label: "T01",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "tile", groupIndex: 1, itemIndex: 0 },
          label: "T10",
          hasShape: true,
          hasLabel: true,
        },
      ],
    };
    const sankeyChart: ChartTargets = {
      preset: "sankey",
      categories: [],
      series: [],
      marks: [],
      sankeyStages: [
        { stageIndex: 0, label: "Input", nodeIds: ["n0", "n1"] },
        { stageIndex: 1, label: "Output", nodeIds: ["n2"] },
      ],
      targets: [
        {
          target: { kind: "sankeyStage", stageIndex: 0 },
          label: "Input",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "sankeyStage", stageIndex: 1 },
          label: "Output",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "sankeyNode", nodeId: "n0" },
          label: "N0",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "sankeyNode", nodeId: "n1" },
          label: "N1",
          hasShape: true,
          hasLabel: true,
        },
        {
          target: { kind: "sankeyNode", nodeId: "n2" },
          label: "N2",
          hasShape: true,
          hasLabel: true,
        },
      ],
    };
    const vbarsChart: ChartTargets = {
      preset: "timelineBars",
      categories: ["Q1", "Q2"],
      series: [],
      marks: [],
      targets: [
        { target: { kind: "bar", categoryIndex: 0 }, label: "Q1", hasShape: true, hasLabel: true },
        { target: { kind: "bar", categoryIndex: 1 }, label: "Q2", hasShape: true, hasLabel: true },
      ],
    };

    const matrixTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "gbars",
              kind: "chart",
              astPath: "gbars",
              rect: RECT,
              detail: { type: "chart", ...gbarsChart },
            },
            {
              id: "sbars",
              kind: "chart",
              astPath: "sbars",
              rect: RECT,
              detail: { type: "chart", ...sbarsChart },
            },
            {
              id: "tmap",
              kind: "chart",
              astPath: "tmap",
              rect: RECT,
              detail: { type: "chart", ...treemapChart },
            },
            {
              id: "snk",
              kind: "chart",
              astPath: "snk",
              rect: RECT,
              detail: { type: "chart", ...sankeyChart },
            },
            {
              id: "vbars",
              kind: "chart",
              astPath: "vbars",
              rect: RECT,
              detail: { type: "chart", ...vbarsChart },
            },
          ],
        },
      ],
    };

    const gbarLeaves: readonly ChartTarget[] = [
      { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
      { kind: "groupedBar", categoryIndex: 0, seriesIndex: 1 },
      { kind: "groupedBar", categoryIndex: 1, seriesIndex: 0 },
      { kind: "groupedBar", categoryIndex: 1, seriesIndex: 1 },
    ];
    const sbarAllTargets: readonly ChartTarget[] = [
      { kind: "stackCategory", categoryIndex: 0 },
      { kind: "stackCategory", categoryIndex: 1 },
      { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 0 },
      { kind: "stackedSegment", categoryIndex: 0, seriesIndex: 1 },
      { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 0 },
      { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 1 },
    ];
    const treemapAllTargets: readonly ChartTarget[] = [
      { kind: "treemapGroup", groupIndex: 0 },
      { kind: "treemapGroup", groupIndex: 1 },
      { kind: "tile", groupIndex: 0, itemIndex: 0 },
      { kind: "tile", groupIndex: 0, itemIndex: 1 },
      { kind: "tile", groupIndex: 1, itemIndex: 0 },
    ];
    const sankeyAllTargets: readonly ChartTarget[] = [
      { kind: "sankeyStage", stageIndex: 0 },
      { kind: "sankeyStage", stageIndex: 1 },
      { kind: "sankeyNode", nodeId: "n0" },
      { kind: "sankeyNode", nodeId: "n1" },
      { kind: "sankeyNode", nodeId: "n2" },
    ];

    const video = { widthPx: 1280, heightPx: 720, fps: 10 };
    const dim = 0.25;

    const assertChartMatrix = (
      sb: StoryboardSpec,
      chartId: string,
      chart: ChartTargets,
      targetsToCheck: readonly ChartTarget[],
      frames: readonly number[],
      expectedFn: (frame: number, t: number, target: ChartTarget, part: ChartPart) => number,
      expectedChromeFn?: (frame: number, t: number) => number,
    ): void => {
      const tl = solveVideoTimeline({ storyboard: sb, targets: matrixTargets, video });
      for (const frame of frames) {
        const unit = tl.stateAt(frame);
        expect(unit.type).toBe("frame");
        if (unit.type !== "frame") {
          continue;
        }
        assertNoDuplicateOverrideTargets(unit.state);
        const t = frame / video.fps;
        const chromeActual = rustResolveChartOpacity(unit.state, chartId, chart, {
          kind: "chrome",
        });
        const chromeExpected = expectedChromeFn !== undefined ? expectedChromeFn(frame, t) : 1;
        expect(Math.abs(chromeActual - chromeExpected)).toBeLessThan(1e-5);
        for (const target of targetsToCheck) {
          for (const part of ALL_CHART_PARTS) {
            const actual = rustResolveChartOpacity(unit.state, chartId, chart, {
              kind: "target",
              target,
              part,
            });
            const expected = expectedFn(frame, t, target, part);
            expect(
              Math.abs(actual - expected),
              `frame=${frame} (t=${t}) chart=${chartId} target=${chartTargetKey(target)} part=${part}: actual=${actual} expected=${expected}`,
            ).toBeLessThan(1e-5);
          }
        }
      }
    };

    // --- 1. Part-scoped container & leaf cross-fades ---
    const crossFadeFrames = [5, 10, 11, 12, 13, 14, 15]; // cross-fade over [1.0, 1.4]

    // 1a. Blocker 1: series(0).shape <-> stackCategory(0).shape on stackedTimelineBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: stackCategoryTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (part !== "shape") {
          return dim;
        }
        const inSeries0 = target.kind === "stackedSegment" && target.seriesIndex === 0;
        const inCat0 =
          (target.kind === "stackCategory" && target.categoryIndex === 0) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 0);
        const share = (inSeries0 ? wOut : 0) + (inCat0 ? wIn : 0);
        return lerp(dim, 1, share);
      },
    );

    // 1b. series(0) (whole) <-> series(0).shape on groupedBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("gbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("gbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "gbars",
      gbarsChart,
      gbarLeaves,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (target.kind !== "groupedBar" || target.seriesIndex !== 0) {
          return dim;
        }
        const share = wOut + (part === "shape" ? wIn : 0);
        return lerp(dim, 1, share);
      },
    );

    // 1c. series(0).shape <-> groupedBar(0, 0) (whole) on groupedBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("gbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "gbars",
      gbarsChart,
      gbarLeaves,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (target.kind !== "groupedBar") {
          return dim;
        }
        const inBeat0 = target.seriesIndex === 0 && part === "shape";
        const inBeat1 = target.categoryIndex === 0 && target.seriesIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // 1d. series(0) (whole) <-> stackCategory(0).shape on stackedTimelineBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("sbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: stackCategoryTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 = target.kind === "stackedSegment" && target.seriesIndex === 0;
        const inBeat1 =
          part === "shape" &&
          ((target.kind === "stackCategory" && target.categoryIndex === 0) ||
            (target.kind === "stackedSegment" && target.categoryIndex === 0));
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // 1e. series(0).shape <-> groupedBar(0, 0).label on groupedBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("gbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: groupedBarTarget("gbars", { category: 0, series: 0 }, "label"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "gbars",
      gbarsChart,
      gbarLeaves,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (target.kind !== "groupedBar") {
          return dim;
        }
        const inBeat0 = target.seriesIndex === 0 && part === "shape";
        const inBeat1 = target.categoryIndex === 0 && target.seriesIndex === 0 && part === "label";
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // --- 2. Blocker 2: Leaf whole-target reveal/popIn during container part-scoped highlight ---
    const entranceFrames = [1, 4, 6, 9, 15]; // delay 0.2, dur 0.8 => unentered, u=0.25, u=0.5, u=0.875, done

    for (const effect of ["reveal", "popIn"] as const) {
      const makeLeafEntrance = (target: ReturnType<typeof groupedBarTarget>) =>
        effect === "reveal"
          ? ({
              effect: "reveal",
              target,
              from: "none",
              delaySec: 0.2,
              durationSec: 0.8,
            } as const)
          : ({
              effect: "popIn",
              target,
              delaySec: 0.2,
              durationSec: 0.8,
            } as const);

      // 2a. groupedBar(0, 0) + highlight(series(0), "shape")
      assertChartMatrix(
        storyboard({
          captions: { mode: "none" },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    makeLeafEntrance(groupedBarTarget("gbars", { category: 0, series: 0 })),
                    {
                      effect: "highlight",
                      target: seriesTarget("gbars", 0, "shape"),
                      dimOpacity: dim,
                      rampInSec: 0,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        "gbars",
        gbarsChart,
        gbarLeaves,
        entranceFrames,
        (_frame, t, target, part) => {
          const isLeaf00 =
            target.kind === "groupedBar" && target.categoryIndex === 0 && target.seriesIndex === 0;
          const ent = isLeaf00 ? delayedEntranceFactorAt(t) : 1;
          const att =
            target.kind === "groupedBar" && target.seriesIndex === 0 && part === "shape" ? 1 : dim;
          return ent * att;
        },
      );

      // 2b. stackedSegment(0, 0) + highlight(series(0), "shape")
      assertChartMatrix(
        storyboard({
          captions: { mode: "none" },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    makeLeafEntrance(stackedSegmentTarget("sbars", { category: 0, series: 0 })),
                    {
                      effect: "highlight",
                      target: seriesTarget("sbars", 0, "shape"),
                      dimOpacity: dim,
                      rampInSec: 0,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        "sbars",
        sbarsChart,
        sbarAllTargets,
        entranceFrames,
        (_frame, t, target, part) => {
          const isSeg00 =
            target.kind === "stackedSegment" &&
            target.categoryIndex === 0 &&
            target.seriesIndex === 0;
          const ent = isSeg00 ? delayedEntranceFactorAt(t) : 1;
          const att =
            target.kind === "stackedSegment" && target.seriesIndex === 0 && part === "shape"
              ? 1
              : dim;
          return ent * att;
        },
      );

      // 2c. stackedSegment(0, 0) + highlight(stackCategory(0), "shape")
      assertChartMatrix(
        storyboard({
          captions: { mode: "none" },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    makeLeafEntrance(stackedSegmentTarget("sbars", { category: 0, series: 0 })),
                    {
                      effect: "highlight",
                      target: stackCategoryTarget("sbars", 0, "shape"),
                      dimOpacity: dim,
                      rampInSec: 0,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        "sbars",
        sbarsChart,
        sbarAllTargets,
        entranceFrames,
        (_frame, t, target, part) => {
          const isSeg00 =
            target.kind === "stackedSegment" &&
            target.categoryIndex === 0 &&
            target.seriesIndex === 0;
          const ent = isSeg00 ? delayedEntranceFactorAt(t) : 1;
          const inCat0 =
            (target.kind === "stackCategory" && target.categoryIndex === 0) ||
            (target.kind === "stackedSegment" && target.categoryIndex === 0);
          const att = inCat0 && part === "shape" ? 1 : dim;
          return ent * att;
        },
      );

      // 2d. tile(0, 0) + highlight(treemapGroup(0), "shape")
      assertChartMatrix(
        storyboard({
          captions: { mode: "none" },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    makeLeafEntrance(tileTarget("tmap", { group: 0, item: 0 })),
                    {
                      effect: "highlight",
                      target: treemapGroupTarget("tmap", 0, "shape"),
                      dimOpacity: dim,
                      rampInSec: 0,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        "tmap",
        treemapChart,
        treemapAllTargets,
        entranceFrames,
        (_frame, t, target, part) => {
          const isTile00 =
            target.kind === "tile" && target.groupIndex === 0 && target.itemIndex === 0;
          const ent = isTile00 ? delayedEntranceFactorAt(t) : 1;
          const inGroup0 =
            (target.kind === "treemapGroup" && target.groupIndex === 0) ||
            (target.kind === "tile" && target.groupIndex === 0);
          const att = inGroup0 && part === "shape" ? 1 : dim;
          return ent * att;
        },
      );

      // 2e. sankeyNode("n0") + highlight(sankeyStage(0), "shape")
      assertChartMatrix(
        storyboard({
          captions: { mode: "none" },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    makeLeafEntrance(sankeyNodeTarget("snk", "n0")),
                    {
                      effect: "highlight",
                      target: sankeyStageTarget("snk", 0, "shape"),
                      dimOpacity: dim,
                      rampInSec: 0,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        "snk",
        sankeyChart,
        sankeyAllTargets,
        entranceFrames,
        (_frame, t, target, part) => {
          const isN0 = target.kind === "sankeyNode" && target.nodeId === "n0";
          const ent = isN0 ? delayedEntranceFactorAt(t) : 1;
          const inStage0 =
            (target.kind === "sankeyStage" && target.stageIndex === 0) ||
            (target.kind === "sankeyNode" && (target.nodeId === "n0" || target.nodeId === "n1"));
          const att = inStage0 && part === "shape" ? 1 : dim;
          return ent * att;
        },
      );
    }

    // --- 3. Blocker 3: growBars(order: "series") on stackedTimelineBars + highlight(stackCategory(0)) & highlight(stackedSegment(0, 1)) ---
    // Series 0: [0.0, 0.8), Series 1: [0.6, 1.4). At t = 1.2s (frame 12), u_1 = 0.75, lateFade = 0.375 (NOT 0.375^2 = 0.140625!).
    const stackedGrowFrames = [2, 5, 8, 11, 12, 13, 16];

    // 3a. growBars(order: "series") + highlight(stackCategory(0))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "growBars",
                    target: nodeTarget("sbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: stackCategoryTarget("sbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      stackedGrowFrames,
      (_frame, t, target, part) => {
        const ent = stackedSeriesGrowEntranceAt(t, target, part);
        const att =
          (target.kind === "stackCategory" && target.categoryIndex === 0) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 0)
            ? 1
            : dim;
        return ent * att;
      },
    );

    // 3b. growBars(order: "series") + highlight(stackedSegment(0, 1))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "growBars",
                    target: nodeTarget("sbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: stackedSegmentTarget("sbars", { category: 0, series: 1 }),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      stackedGrowFrames,
      (_frame, t, target, part) => {
        const ent = stackedSeriesGrowEntranceAt(t, target, part);
        const att =
          target.kind === "stackedSegment" && target.categoryIndex === 0 && target.seriesIndex === 1
            ? 1
            : dim;
        return ent * att;
      },
    );

    // --- 4. Pass 1 & Pass 2 combinations + role entrance under full Rust 5-tier equivalence ---
    // 4a. reveal(chartRole("data")) + highlight(bar(0))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: chartRoleTarget("vbars", "data"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: barTarget("vbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "vbars",
      vbarsChart,
      [
        { kind: "bar", categoryIndex: 0 },
        { kind: "bar", categoryIndex: 1 },
      ],
      entranceFrames,
      (_frame, t, target) => {
        const ent = delayedEntranceFactorAt(t);
        const att = target.kind === "bar" && target.categoryIndex === 0 ? 1 : dim;
        return ent * att;
      },
    );

    // 4b. reveal(series(0), "shape") + highlight(groupedBar(0, 0))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: seriesTarget("gbars", 0, "shape"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "gbars",
      gbarsChart,
      gbarLeaves,
      entranceFrames,
      (_frame, t, target, part) => {
        const ent =
          target.kind === "groupedBar" && target.seriesIndex === 0 && part === "shape"
            ? delayedEntranceFactorAt(t)
            : 1;
        const att =
          target.kind === "groupedBar" && target.categoryIndex === 0 && target.seriesIndex === 0
            ? 1
            : dim;
        return ent * att;
      },
    );

    // 4c. reveal(stackCategory(1)) + highlight(series(0))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: stackCategoryTarget("sbars", 1),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: seriesTarget("sbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      entranceFrames,
      (_frame, t, target) => {
        const inCat1 =
          (target.kind === "stackCategory" && target.categoryIndex === 1) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 1);
        const ent = inCat1 ? delayedEntranceFactorAt(t) : 1;
        const att = target.kind === "stackedSegment" && target.seriesIndex === 0 ? 1 : dim;
        return ent * att;
      },
    );

    // 4d. reveal(series(1), "shape") + highlight(stackCategory(0), "shape")
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: seriesTarget("sbars", 1, "shape"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: stackCategoryTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      entranceFrames,
      (_frame, t, target, part) => {
        const ent =
          target.kind === "stackedSegment" && target.seriesIndex === 1 && part === "shape"
            ? delayedEntranceFactorAt(t)
            : 1;
        const inCat0 =
          (target.kind === "stackCategory" && target.categoryIndex === 0) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 0);
        const att = inCat0 && part === "shape" ? 1 : dim;
        return ent * att;
      },
    );

    // 4e. growBars(order: "series") on groupedBars + highlight(groupedBar(0, 0))
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "growBars",
                    target: nodeTarget("gbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "gbars",
      gbarsChart,
      gbarLeaves,
      stackedGrowFrames,
      (_frame, t, target, part) => {
        if (target.kind !== "groupedBar") {
          return dim;
        }
        const start = target.seriesIndex * 0.6;
        const end = start + 0.8;
        let ent = 1;
        if (t < start) {
          ent = 0;
        } else if (t < end && (part === "label" || part === "backdrop")) {
          ent = lateFade((t - start) / 0.8, 0.6, 1.0);
        }
        const att = target.categoryIndex === 0 && target.seriesIndex === 0 ? 1 : dim;
        return ent * att;
      },
    );

    // 4f. stackCategory(0) (whole) <-> series(0).shape reverse cross-fade & treemap/sankey part cross-fades
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: stackCategoryTarget("sbars", 0),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: seriesTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          (target.kind === "stackCategory" && target.categoryIndex === 0) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 0);
        const inBeat1 =
          part === "shape" && target.kind === "stackedSegment" && target.seriesIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: treemapGroupTarget("tmap", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: tileTarget("tmap", { group: 0, item: 0 }),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "tmap",
      treemapChart,
      treemapAllTargets,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          part === "shape" &&
          ((target.kind === "treemapGroup" && target.groupIndex === 0) ||
            (target.kind === "tile" && target.groupIndex === 0));
        const inBeat1 = target.kind === "tile" && target.groupIndex === 0 && target.itemIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: sankeyStageTarget("snk", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    releaseDurationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "highlight",
                    target: sankeyNodeTarget("snk", "n0"),
                    dimOpacity: dim,
                    rampInSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "snk",
      sankeyChart,
      sankeyAllTargets,
      crossFadeFrames,
      (_frame, t, target, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          part === "shape" &&
          ((target.kind === "sankeyStage" && target.stageIndex === 0) ||
            (target.kind === "sankeyNode" && (target.nodeId === "n0" || target.nodeId === "n1")));
        const inBeat1 = target.kind === "sankeyNode" && target.nodeId === "n0";
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // 4g. reveal(stackCategory(1)) + highlight(series(0), "shape")
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: stackCategoryTarget("sbars", 1),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: seriesTarget("sbars", 0, "shape"),
                    dimOpacity: dim,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      "sbars",
      sbarsChart,
      sbarAllTargets,
      entranceFrames,
      (_frame, t, target, part) => {
        const inCat1 =
          (target.kind === "stackCategory" && target.categoryIndex === 1) ||
          (target.kind === "stackedSegment" && target.categoryIndex === 1);
        const ent = inCat1 ? delayedEntranceFactorAt(t) : 1;
        const att =
          target.kind === "stackedSegment" && target.seriesIndex === 0 && part === "shape"
            ? 1
            : dim;
        return ent * att;
      },
    );
  });
});

describe("CFR snapping, cross-page transitions, sidecar default, slot captions & run deduplication (Scenario 6)", () => {
  const targets = makeTimelineTargets();

  it("defaults omitted captions.mode to sidecar across all aspect ratios and enforces CFR padding, transitions, and run-plan invariants", () => {
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.35 },
          beats: [
            {
              id: "s0b0",
              caption: "First beat",
              pauseAfter: 0.35,
              actions: [{ effect: "reveal", target: nodeTarget("hero"), durationSec: 0.3 }],
            },
            { id: "s0b1", caption: "Second beat", pauseAfter: 0.6 },
          ],
        }),
        scene({
          pageId: "p2",
          transition: { type: "slide", direction: "left", durationSec: 0.4 }, // ignored on final scene
          beats: [{ id: "s1b0", pauseAfter: 1.0 }], // silent beat
        }),
      ],
    });

    for (const preset of [VIDEO_PRESETS["1080p"], VIDEO_PRESETS.vertical1080p]) {
      const tl = solveVideoTimeline({
        storyboard: sb,
        targets,
        video: preset,
        beatDurations: { s0b0: 1.23, s0b1: 1.05 },
      });

      expect(tl.defaultCaptionMode).toBe("sidecar");
      expect(tl.scenes).toHaveLength(2);
      const sc0 = tl.scenes[0];
      const sc1 = tl.scenes[1];
      expect(sc0?.captionMode).toBe("sidecar");
      expect(sc0?.captionTarget).toBeUndefined();
      expect(sc0?.captionFit).toBeUndefined();
      expect(sc0?.captionHideWhenEmpty).toBeUndefined();
      expect(sc1?.captionMode).toBe("sidecar");

      // Every beat has exactSilencePadSec >= 0 and non-inflated transition inside trailing pauseAfter
      for (const sc of tl.scenes) {
        for (const b of sc.beats) {
          expect(b.exactSilencePadSec).toBeGreaterThanOrEqual(0);
          expect(Object.is(b.exactSilencePadSec, -0)).toBe(false);
        }
      }
      expect(sc0?.transitionFrames).toBe(Math.round(0.35 * 30));
      expect(sc1?.transitionFrames).toBe(0);
      expect(sc0?.transitionStartFrame).toBeGreaterThanOrEqual(sc0?.beats[1]?.speechEndFrame ?? 0);

      // Resting captioned beat & silent beat & transitions have exact `{}` with zero TransitionSpec.caption
      const restCaptioned = tl.stateAt(sc0?.beats[1]?.startFrame ?? 0);
      expect(restCaptioned.type).toBe("frame");
      if (restCaptioned.type === "frame") {
        expect(restCaptioned.state).toEqual({});
      }

      const trFrame = tl.stateAt(sc0?.transitionStartFrame ?? 0);
      expect(trFrame.type).toBe("transition");
      if (trFrame.type === "transition") {
        expect(trFrame.transition.fromState).toBeUndefined();
        expect(trFrame.transition.toState).toBeUndefined();
        expect("caption" in trFrame.transition).toBe(false);
        expect(trFrame.transition.progress).toBeGreaterThan(0);
        expect(trFrame.transition.progress).toBeLessThan(1);
      }

      const silentFrame = tl.stateAt(sc1?.startFrame ?? 0);
      expect(silentFrame.type).toBe("frame");
      if (silentFrame.type === "frame") {
        expect(silentFrame.state).toEqual({});
      }

      // Run-plan invariants: contiguous [0, totalFrames), distinct neighbors, exact accounting
      let cursor = 0;
      let prevJson: string | undefined;
      for (const run of tl.renderPlan) {
        expect(run.startFrame).toBe(cursor);
        expect(run.repeatCount).toBeGreaterThanOrEqual(1);
        expect(run.isStaticHold).toBe(run.unit.type === "frame" && run.repeatCount > 1);
        const curJson = JSON.stringify(run.unit);
        if (prevJson !== undefined) {
          expect(curJson).not.toBe(prevJson);
        }
        prevJson = curJson;
        cursor += run.repeatCount;
      }
      expect(cursor).toBe(tl.totalFrames);
      expect(tl.uniqueRenderUnits).toBe(tl.renderPlan.length);
      expect(tl.activeFrames + tl.staticHoldFrames + tl.transitionFrames).toBe(tl.totalFrames);
      expect(tl.staticHoldFrames).toBeGreaterThan(0);
    }
  });

  it("emits exact textFill overrides for mode: 'slot' across fit: fixed (hideWhenEmpty false/true), fit: hug, silent beats, and transitions", () => {
    const video = { widthPx: 1280, heightPx: 720, fps: 10 };

    // 1. fit: "fixed" + hideWhenEmpty: false (default) -> silent beats & transitions emit textFill: { text: "", fit: "fixed" }
    const fixedKeepSb = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed" },
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [
            { id: "b1", caption: "Fixed cue", durationSec: 0.4, pauseAfter: 0.1 },
            { id: "b2-silent", pauseAfter: 0.4 },
          ],
        }),
        scene({
          pageId: "p2",
          captions: { mode: "none" },
          beats: [{ id: "b3-none", caption: "Suppressed by mode none", durationSec: 0.4 }],
        }),
      ],
    });
    const tlFixedKeep = solveVideoTimeline({ storyboard: fixedKeepSb, targets, video });
    expect(tlFixedKeep.scenes[0]?.captionMode).toBe("slot");
    expect(tlFixedKeep.scenes[0]?.captionTarget).toBe("cap-slot");
    expect(tlFixedKeep.scenes[0]?.captionFit).toBe("fixed");
    expect(tlFixedKeep.scenes[0]?.captionHideWhenEmpty).toBe(false);
    expect(tlFixedKeep.scenes[1]?.captionMode).toBe("none");
    expect(tlFixedKeep.scenes[1]?.captionTarget).toBeUndefined();

    const fkCaptioned = tlFixedKeep.stateAt(0);
    expect(fkCaptioned.type).toBe("frame");
    if (fkCaptioned.type === "frame") {
      expect(fkCaptioned.state).toEqual({
        overrides: [
          {
            target: { type: "node", id: "cap-slot" },
            textFill: { text: "Fixed cue", fit: "fixed" },
          },
        ],
      });
    }
    const fkSilent = tlFixedKeep.stateAt(tlFixedKeep.scenes[0]?.beats[1]?.startFrame ?? 0);
    expect(fkSilent.type).toBe("frame");
    if (fkSilent.type === "frame") {
      expect(fkSilent.state).toEqual({
        overrides: [
          {
            target: { type: "node", id: "cap-slot" },
            textFill: { text: "", fit: "fixed" },
          },
        ],
      });
    }
    const fkTr = tlFixedKeep.stateAt(tlFixedKeep.scenes[0]?.transitionStartFrame ?? 0);
    expect(fkTr.type).toBe("transition");
    if (fkTr.type === "transition") {
      expect(fkTr.transition.fromState).toEqual({
        overrides: [
          {
            target: { type: "node", id: "cap-slot" },
            textFill: { text: "", fit: "fixed" },
          },
        ],
      });
      expect(fkTr.transition.toState).toBeUndefined();
    }

    // 2. fit: "fixed" + hideWhenEmpty: true -> silent beats & transitions emit opacity: 0 on slot
    const fixedHideSb = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed", hideWhenEmpty: true },
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "slide", direction: "left", durationSec: 0.2 },
          beats: [{ id: "fh1", caption: "Hide empty fixed", durationSec: 0.4, pauseAfter: 0.3 }],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "fh2-silent", pauseAfter: 0.4 }],
        }),
      ],
    });
    const tlFixedHide = solveVideoTimeline({ storyboard: fixedHideSb, targets, video });
    expect(tlFixedHide.scenes[0]?.captionHideWhenEmpty).toBe(true);
    const fhTr = tlFixedHide.stateAt(tlFixedHide.scenes[0]?.transitionStartFrame ?? 0);
    expect(fhTr.type).toBe("transition");
    if (fhTr.type === "transition") {
      expect(fhTr.transition.fromState).toEqual({
        overrides: [{ target: { type: "node", id: "cap-slot" }, opacity: 0 }],
      });
      expect(fhTr.transition.toState).toEqual({
        overrides: [{ target: { type: "node", id: "cap-slot" }, opacity: 0 }],
      });
    }
    const fhSilent = tlFixedHide.stateAt(tlFixedHide.scenes[1]?.startFrame ?? 0);
    expect(fhSilent.type).toBe("frame");
    if (fhSilent.type === "frame") {
      expect(fhSilent.state).toEqual({
        overrides: [{ target: { type: "node", id: "cap-slot" }, opacity: 0 }],
      });
    }

    // 3. fit: "hug" -> captioned beats emit { text, fit: "hug" }; silent beats & transitions emit { text: "", fit: "hug" }
    const hugSb = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "hug" },
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [{ id: "h1", caption: "Hug pill cue", durationSec: 0.4, pauseAfter: 0.3 }],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "h2-silent", pauseAfter: 0.4 }],
        }),
      ],
    });
    const tlHug = solveVideoTimeline({ storyboard: hugSb, targets, video });
    expect(tlHug.scenes[0]?.captionFit).toBe("hug");
    expect(tlHug.scenes[0]?.captionHideWhenEmpty).toBe(true);
    const hugCaptioned = tlHug.stateAt(0);
    expect(hugCaptioned.type).toBe("frame");
    if (hugCaptioned.type === "frame") {
      expect(hugCaptioned.state).toEqual({
        overrides: [
          {
            target: { type: "node", id: "cap-slot" },
            textFill: { text: "Hug pill cue", fit: "hug" },
          },
        ],
      });
    }
    const hugTr = tlHug.stateAt(tlHug.scenes[0]?.transitionStartFrame ?? 0);
    expect(hugTr.type).toBe("transition");
    if (hugTr.type === "transition") {
      expect(hugTr.transition.fromState).toEqual({
        overrides: [
          { target: { type: "node", id: "cap-slot" }, textFill: { text: "", fit: "hug" } },
        ],
      });
      expect(hugTr.transition.toState).toEqual({
        overrides: [
          { target: { type: "node", id: "cap-slot" }, textFill: { text: "", fit: "hug" } },
        ],
      });
    }
    const hugSilent = tlHug.stateAt(tlHug.scenes[1]?.startFrame ?? 0);
    expect(hugSilent.type).toBe("frame");
    if (hugSilent.type === "frame") {
      expect(hugSilent.state).toEqual({
        overrides: [
          { target: { type: "node", id: "cap-slot" }, textFill: { text: "", fit: "hug" } },
        ],
      });
    }
  });

  it("fails fast with F10Error(INVALID_VALUE) when speech durations are missing without estimateMissingDurations", () => {
    const sb = storyboard({
      scenes: [scene({ pageId: "p1", beats: [{ caption: "Spoken line" }] })],
    });
    let caught: unknown;
    try {
      solveVideoTimeline({ storyboard: sb, targets, video: VIDEO_PRESETS["1080p"] });
    } catch (err: unknown) {
      caught = err;
    }
    expect(caught).toBeInstanceOf(F10Error);
    if (isF10Error(caught)) {
      expect(caught.code).toBe("INVALID_VALUE");
      expect(caught.message).toContain("MISSING_BEAT_DURATION");
    }

    // Opt-in estimateMissingDurations succeeds deterministically
    const estimated = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: VIDEO_PRESETS["1080p"],
      estimateMissingDurations: true,
    });
    expect(estimated.totalFrames).toBeGreaterThan(0);
  });

  it("validates raw unbuilt StoryboardSpec inputs upfront while preserving collected audit errors", () => {
    const invalidRawSpecs: readonly StoryboardSpec[] = [
      // Malformed emphasisBox strokeColor
      {
        scenes: [
          {
            pageId: "p1",
            beats: [
              {
                pauseAfter: 1,
                actions: [
                  {
                    effect: "emphasisBox",
                    target: nodeTarget("hero"),
                    strokeColor: "not-a-hex-color",
                  },
                ],
              },
            ],
          },
        ],
      },
      // Non-positive f32 emphasisBox strokeWidth (0 and f32 subnormal underflow)
      {
        scenes: [
          {
            pageId: "p1",
            beats: [
              {
                pauseAfter: 1,
                actions: [
                  {
                    effect: "emphasisBox",
                    target: nodeTarget("hero"),
                    strokeWidth: 0,
                  },
                ],
              },
            ],
          },
        ],
      },
      {
        scenes: [
          {
            pageId: "p1",
            beats: [
              {
                pauseAfter: 1,
                actions: [
                  {
                    effect: "emphasisBox",
                    target: nodeTarget("hero"),
                    strokeWidth: 1e-46,
                  },
                ],
              },
            ],
          },
        ],
      },
      // Empty pronunciation key (even with no spoken/captioned beats)
      {
        pronunciations: { "": "bad" },
        scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }],
      },
      // Invalid slot-only caption field on mode: "sidecar"
      {
        captions: {
          mode: "sidecar",
          target: "cap-slot",
        },
        scenes: [{ pageId: "p1", beats: [{ caption: "Hi", durationSec: 1 }] }],
      },
      // Invalid hideWhenEmpty: false with fit: "hug"
      {
        captions: {
          mode: "slot",
          target: "cap-slot",
          fit: "hug",
          hideWhenEmpty: false,
        },
        scenes: [{ pageId: "p1", beats: [{ caption: "Hi", durationSec: 1 }] }],
      },
      // Forbidden control character in caption
      {
        scenes: [{ pageId: "p1", beats: [{ caption: "Bad\u0007bell", durationSec: 1 }] }],
      },
    ];

    for (const rawSpec of invalidRawSpecs) {
      expectInvalidValue(() =>
        solveVideoTimeline({ storyboard: rawSpec, targets, video: VIDEO_PRESETS["1080p"] }),
      );
      expectInvalidValue(() =>
        auditVideoTimeline({ storyboard: rawSpec, targets, video: VIDEO_PRESETS["1080p"] }),
      );
      expectInvalidValue(() => buildCaptionCheckRequest(rawSpec, targets));
    }

    // Unknown own key on raw spec (via Reflect.apply without type casts)
    const rawWithUnknownKey: Record<string, unknown> = {
      scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }],
      unknownProp: true,
    };
    expectInvalidValue(() =>
      Reflect.apply(solveVideoTimeline, undefined, [
        { storyboard: rawWithUnknownKey, targets, video: VIDEO_PRESETS["1080p"] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(auditVideoTimeline, undefined, [
        { storyboard: rawWithUnknownKey, targets, video: VIDEO_PRESETS["1080p"] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(buildCaptionCheckRequest, undefined, [rawWithUnknownKey, targets]),
    );

    // Raw unbuilt StoryboardSpec with collected audit errors still collects all diagnostics cleanly
    const rawAuditErrors: StoryboardSpec = {
      scenes: [
        {
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.5 },
          beats: [
            {
              id: "dup-id",
              durationSec: 0,
              pauseAfter: 0,
              actions: [{ effect: "growBars", target: nodeTarget("title") }],
            },
            {
              id: "dup-id",
              durationSec: 1,
              pauseAfter: 0.2,
            },
          ],
        },
        {
          pageId: "p2",
          beats: [],
        },
      ],
    };
    const report = auditVideoTimeline({
      storyboard: rawAuditErrors,
      targets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(report.hasErrors).toBe(true);
    const codes = new Set(report.diagnostics.map((d) => d.code));
    expect(codes.has("INVALID_BEAT_TIMING")).toBe(true);
    expect(codes.has("INVALID_TRANSITION_DURATION")).toBe(true);
    expect(codes.has("INCOMPATIBLE_ACTION_TARGET")).toBe(true);
    expect(codes.has("EMPTY_SCENE")).toBe(true);
  });
});
