import { describe, expect, it } from "vitest";

import type {
  ChartTarget,
  ChartTargets,
  DocumentTargets,
  NodeTargetInfo,
} from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline, buildCaptionCheckRequest } from "../../src/video/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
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

function stackedSeriesGrowEntranceAt(t: number, chartTarget: ChartTarget, part: ChartPart): number {
  const s1Start = 0.6;
  const s1End = 1.4;
  const finalFade =
    t < s1Start ? 0 : t >= s1End ? 1 : lateFade((t - s1Start) / (s1End - s1Start), 0.6, 1.0);
  if (chartTarget.kind === "stackCategory") {
    return part === "stroke" || part === "label" || part === "backdrop" ? finalFade : 1;
  }
  if (chartTarget.kind === "stackedSegment") {
    if (chartTarget.seriesIndex === 1 && t < s1Start) {
      return 0;
    }
    if (part === "stroke" || part === "label" || part === "backdrop") {
      return finalFade;
    }
    return 1;
  }
  return 1;
}

function makeDelayedLeafReveal(sel: ReturnType<typeof target.groupedBar>) {
  return {
    effect: "reveal",
    target: sel,
    from: "none",
    delaySec: 0.2,
    durationSec: 0.8,
  } as const;
}

describe("scene-entry visibility, 6-action FrameState emission, unified draw & resting identity (Scenario 7)", () => {
  const targets = makeTimelineTargets();

  it("hides entrance targets at scene entry, emits exact vertical/horizontal revealChart, unified draw, flat revealRows, and hits exact {} at rest", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      defaults: { releaseDurationSec: 0.1 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [
                { effect: "reveal", target: target.node("hero"), delaySec: 0.2, durationSec: 0.4 },
                {
                  effect: "reveal",
                  target: target.node("badge"),
                  from: "none",
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "revealChart",
                  target: target.node("vbars"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealChart",
                  target: target.node("hbars"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealChart",
                  target: target.node("bridge"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "draw",
                  target: target.node("rule"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "draw",
                  target: target.node("lines"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "draw",
                  target: target.mark("vbars", 0),
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "draw",
                  target: target.mark("vbars", 1),
                  delaySec: 0.1,
                  durationSec: 0.4,
                },
                {
                  effect: "draw",
                  target: target.node("diag"),
                  delaySec: 0.1,
                  durationSec: 0.4,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: target.node("tbl"),
                  delaySec: 0.1,
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: target.node("lst"),
                  delaySec: 0.1,
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "emphasisBox",
                  target: target.node("untargeted"),
                  delaySec: 0.2,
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
      expect(map0.get(frameTargetKey({ type: "node", id: "rule" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "lbl-edge" }))?.opacity).toBe(0);
      expect(map0.get(frameTargetKey({ type: "node", id: "untargeted" }))).toBeUndefined();
      expect(f0.state.emphasisBoxes).toBeUndefined();
    }

    // Mid-entrance frame (t = 0.25s = frame 5): verify vertical scaleY vs horizontal scaleX, baseline anchor,
    // label lateFade, flat list revealRows, and minimal { progress } StrokeReveal on draw targets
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

      // Hero reveal uses fixed internal 12pt translateY
      const heroOv = map5.get(frameTargetKey({ type: "node", id: "hero" }));
      expect(heroOv?.opacity).toBeGreaterThan(0);
      expect(heroOv?.transform?.translateY).toBeGreaterThan(0);
      expect(heroOv?.transform?.translateY).toBeLessThan(12);

      // Callout draw emits { progress } strokeReveal on leader, reveals marker on p > 0, holds label/backdrop at 0 before 0.85
      const calloutLeader = map5.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "mark", markIndex: 1 },
          part: "leader",
        }),
      );
      expect(calloutLeader?.strokeReveal).toBeDefined();
      expect(Object.keys(calloutLeader?.strokeReveal ?? {})).toEqual(["progress"]);
      expect(
        map5.get(
          frameTargetKey({
            type: "chart",
            id: "vbars",
            target: { kind: "mark", markIndex: 1 },
            part: "marker",
          }),
        ),
      ).toBeUndefined();
      expect(
        map5.get(
          frameTargetKey({
            type: "chart",
            id: "vbars",
            target: { kind: "mark", markIndex: 1 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);

      // Diagram edge, bus, rule, and growthArrow all emit minimal { progress } StrokeReveal only
      const edgeOv = map5.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }));
      const busOv = map5.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 1 }));
      const ruleOv = map5.get(frameTargetKey({ type: "node", id: "rule" }));
      expect(Object.keys(edgeOv?.strokeReveal ?? {})).toEqual(["progress"]);
      expect(Object.keys(busOv?.strokeReveal ?? {})).toEqual(["progress"]);
      expect(Object.keys(ruleOv?.strokeReveal ?? {})).toEqual(["progress"]);
      expect(edgeOv?.strokeReveal?.progress).toBeGreaterThan(0);
      expect(busOv?.strokeReveal?.progress).toBeGreaterThan(0);

      // List revealRows is flat DFS per-item (item 0 started at 0.1s, item 1 at 0.15s, item 2 at 0.2s)
      const list0 = map5.get(frameTargetKey({ type: "listItem", id: "lst", index: 0 }))?.opacity;
      const list1 = map5.get(frameTargetKey({ type: "listItem", id: "lst", index: 1 }))?.opacity;
      const list2 = map5.get(frameTargetKey({ type: "listItem", id: "lst", index: 2 }))?.opacity;
      expect(list0).toBeGreaterThan(list1 ?? 0);
      expect(list1).toBeGreaterThan(list2 ?? 0);
      expect(list2).toBeGreaterThan(0);
    }

    // Late entrance frame (t = 0.45s = frame 9): bar 0 label late-fading in (u = 0.875 in [0.6, 1.0])
    // and callout label / diagram auto-label late-fading in (p = easeOutCubic(0.875) > 0.85)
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

      const calloutLabel = map9.get(
        frameTargetKey({
          type: "chart",
          id: "vbars",
          target: { kind: "mark", markIndex: 1 },
          part: "label",
        }),
      );
      expect(calloutLabel?.opacity).toBeGreaterThan(0);
      expect(calloutLabel?.opacity).toBeLessThan(1);

      const edgeLbl = map9.get(frameTargetKey({ type: "node", id: "lbl-edge" }));
      expect(edgeLbl?.opacity).toBeGreaterThan(0);
      expect(edgeLbl?.opacity).toBeLessThan(1);
    }

    // Resting frame in beat 1 after emphasisBox release (t = 2.0s = frame 40): exact `{}`!
    const f40 = timeline.stateAt(40);
    expect(f40.type).toBe("frame");
    if (f40.type === "frame") {
      expect(f40.state).toEqual({});
    }
  });

  it("uses unified draw defaults (0.1s stagger, 0.55s duration) and yields diagram auto-label fade to explicit entrances", () => {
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
                // Omit staggerSec and durationSec -> defaults 0.1s stagger, 0.55s duration
                { effect: "draw", target: target.node("diag") },
                // Explicit entrance on lbl-edge delayed to 1.0s -> draw must yield cleanly
                {
                  effect: "reveal",
                  target: target.node("lbl-edge"),
                  from: "none",
                  delaySec: 1.0,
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
      video: { widthPx: 1280, heightPx: 720, fps: 20 },
    });

    // At t = 0.05s (frame 1): edge 0 started at t = 0 (progress > 0), bus 1 hasn't started yet (stagger = 0.1s)
    const f1 = tl.stateAt(1);
    expect(f1.type).toBe("frame");
    if (f1.type === "frame") {
      const m = new Map((f1.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }))?.strokeReveal
          ?.progress,
      ).toBeGreaterThan(0);
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 1 }))?.opacity,
      ).toBe(0);
    }

    // At t = 0.5s (frame 10): edge 0 still drawing (duration = 0.55s); bus 1 drawing (started 0.1s, ends 0.65s)
    const f10 = tl.stateAt(10);
    expect(f10.type).toBe("frame");
    if (f10.type === "frame") {
      const m = new Map((f10.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const edgeP = m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }))
        ?.strokeReveal?.progress;
      expect(edgeP).toBeGreaterThan(0);
      expect(edgeP).toBeLessThan(1);
    }

    // At t = 0.7s (frame 14): both connectors finished (0.65s), yet explicit-entrance lbl-edge MUST STILL BE 0 (starts at 1.0s)!
    const f14 = tl.stateAt(14);
    expect(f14.type).toBe("frame");
    if (f14.type === "frame") {
      const m = new Map((f14.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 })),
      ).toBeUndefined();
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 1 })),
      ).toBeUndefined();
      expect(m.get(frameTargetKey({ type: "node", id: "lbl-edge" }))?.opacity).toBe(0);
    }

    // At t = 1.2s (frame 24): lbl-edge mid-reveal (u = 0.5)
    const f24 = tl.stateAt(24);
    expect(f24.type).toBe("frame");
    if (f24.type === "frame") {
      const m = new Map((f24.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m.get(frameTargetKey({ type: "node", id: "lbl-edge" }))?.opacity).toBeCloseTo(
        easeOutCubic(0.5),
        12,
      );
    }
  });

  it("holds stacked-bar StackCategory separators/totals until final series under revealChart order: series", () => {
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
                  effect: "revealChart",
                  target: target.node("sbars"),
                  order: "series",
                  staggerSec: 0.5,
                  durationSec: 0.5,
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
    }

    // At t = 1.2s (frame 12): stacked bars finished -> resting exact `{}`
    const f12 = timeline.stateAt(12);
    expect(f12.type).toBe("frame");
    if (f12.type === "frame") {
      expect(f12.state).toEqual({});
    }
  });
});

describe("zero-flash spotlight cross-fade & container opacity models (Scenario 6)", () => {
  const targets = makeTimelineTargets();

  it("cross-fades consecutive chart and table row highlights without flashing siblings toward 1.0, keeping un-entered siblings at 0 and headers/chrome at 1", () => {
    const sb = storyboard({
      captions: { mode: "none" },
      defaults: { releaseDurationSec: 0.25 },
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
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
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
                  target: target.bar("vbars", 3),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl", 2),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
                // Keep bar 2 un-entered until beat 2!
              ],
            },
            {
              id: "b2",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [{ effect: "reveal", target: target.bar("vbars", 2), durationSec: 0.2 }],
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
      defaults: { releaseDurationSec: 0.2 },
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
                  target: target.series("gbars", 0),
                  dimOpacity: 0.2,
                },
                {
                  effect: "highlight",
                  target: target.diagramBusBranch("diag", 1, 0),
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
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.2,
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
              actions: [{ effect: "highlight", target: target.diagramConnector("diag", 0) }],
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
      defaults: { releaseDurationSec: 0.4 },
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
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.2,
                },
                {
                  effect: "highlight",
                  target: target.bar("vbars", 1),
                  dimOpacity: 0.2,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", 3),
                  dimOpacity: 0.4,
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

    // Mid-ramp-in of beat 0 (fixed 0.2s ramp-in -> midpoint t = 0.1s = frame 2): BOTH Bar 0 and Bar 1 MUST stay strictly 1.0 while siblings dim to 0.6
    const f2 = tl.stateAt(2);
    expect(f2.type).toBe("frame");
    if (f2.type === "frame") {
      const m = new Map((f2.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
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

  it("modulates chart reveal by active highlight without flashing above dimOpacity, popping spotlighted descendants, or double-multiplying", () => {
    // 1. reveal(bar 1) during highlight(bar 0) + cross-fading reveal(bar 3) during highlight(bar 3)
    const sb = storyboard({
      captions: { mode: "none" },
      defaults: { releaseDurationSec: 0.4 },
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
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
                {
                  effect: "reveal",
                  target: target.bar("vbars", 1),
                  from: "none",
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
                  target: target.bar("vbars", 3),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
                {
                  effect: "reveal",
                  target: target.bar("vbars", 3),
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
    // Non-spotlighted bar 1 (reveal) MUST be e * 0.25 = 0.21875 (never > 0.25!).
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
                  target: target.series("gbars", 0),
                  from: "none",
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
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

    // At t = 0.2s (frame 2): u = 0.25, e = easeOutCubic(0.25) = 0.578125; highlight ramp-in complete (w = 1)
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

  it("emits Tier 4 stackedSegment opacity 0 when highlighting stackCategory while a series is un-entered under revealChart order: series", () => {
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
                  effect: "revealChart",
                  target: target.node("sbars"),
                  order: "series",
                  staggerSec: 1.0,
                  durationSec: 0.5,
                },
                {
                  effect: "highlight",
                  target: target.stackCategory("sbars", 0),
                  dimOpacity: 0.25,
                  delaySec: 0.5,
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

    // At t = 0.8s (frame 8): Series 0 finished, Series 1 is un-entered (< 1.0s), stackCategory 0 is highlighted (1.0).
    // Tier 4 stackedSegment(0, 1) MUST be explicitly emitted with opacity: 0 to dominate Tier 2 stackCategory(0)!
    const f8 = tl.stateAt(8);
    expect(f8.type).toBe("frame");
    if (f8.type === "frame") {
      assertNoDuplicateOverrideTargets(f8.state);
      const m = new Map((f8.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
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

    // Case 1: revealChart(order: "series") + highlight(groupedBar(0, 0)):
    // Tier 5 label/backdrop overrides block premature label leak at u < 0.6 and smoothly fade over [0.6, 1.0].
    const sbCase1 = storyboard({
      captions: { mode: "none" },
      defaults: { releaseDurationSec: 0.2 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.4,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("gbars"),
                  order: "series",
                  durationSec: 0.8,
                  staggerSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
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
                  target: target.series("gbars", 0, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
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
                  target: target.stackCategory("sbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("sbars", 0),
                  dimOpacity: 0.25,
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
                  target: target.stackCategory("sbars", 1),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("sbars", 0, "shape"),
                  dimOpacity: 0.25,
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
                  target: target.series("sbars", 1, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.stackCategory("sbars", 0, "shape"),
                  dimOpacity: 0.25,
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

  it("satisfies mathematical 5-tier Rust opacity equivalence across part-scoped cross-fades, leaf entrances under part spotlights, and stacked revealChart", () => {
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
    const dimAt = (t: number): number => (t < 0.2 ? lerp(1, dim, easeInOutCubic(t / 0.2)) : dim);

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
        for (const chartTarget of targetsToCheck) {
          for (const part of ALL_CHART_PARTS) {
            const actual = rustResolveChartOpacity(unit.state, chartId, chart, {
              kind: "target",
              target: chartTarget,
              part,
            });
            const expected = expectedFn(frame, t, chartTarget, part);
            expect(
              Math.abs(actual - expected),
              `frame=${frame} (t=${t}) chart=${chartId} target=${chartTargetKey(chartTarget)} part=${part}: actual=${actual} expected=${expected}`,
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
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.series("sbars", 0, "shape"),
                    dimOpacity: dim,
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
                    target: target.stackCategory("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (part !== "shape") {
          return dim;
        }
        const inSeries0 = ct.kind === "stackedSegment" && ct.seriesIndex === 0;
        const inCat0 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 0);
        const share = (inSeries0 ? wOut : 0) + (inCat0 ? wIn : 0);
        return lerp(dim, 1, share);
      },
    );

    // 1b. series(0) (whole) <-> series(0).shape on groupedBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.series("gbars", 0),
                    dimOpacity: dim,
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
                    target: target.series("gbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (ct.kind !== "groupedBar" || ct.seriesIndex !== 0) {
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
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.series("gbars", 0, "shape"),
                    dimOpacity: dim,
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
                    target: target.groupedBar("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (ct.kind !== "groupedBar") {
          return dim;
        }
        const inBeat0 = ct.seriesIndex === 0 && part === "shape";
        const inBeat1 = ct.categoryIndex === 0 && ct.seriesIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // 1d. series(0) (whole) <-> stackCategory(0).shape on stackedTimelineBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.series("sbars", 0),
                    dimOpacity: dim,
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
                    target: target.stackCategory("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 = ct.kind === "stackedSegment" && ct.seriesIndex === 0;
        const inBeat1 =
          part === "shape" &&
          ((ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
            (ct.kind === "stackedSegment" && ct.categoryIndex === 0));
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // 1e. series(0).shape <-> groupedBar(0, 0).label on groupedBars
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.series("gbars", 0, "shape"),
                    dimOpacity: dim,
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
                    target: target.groupedBar("gbars", { category: 0, series: 0 }, "label"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        if (ct.kind !== "groupedBar") {
          return dim;
        }
        const inBeat0 = ct.seriesIndex === 0 && part === "shape";
        const inBeat1 = ct.categoryIndex === 0 && ct.seriesIndex === 0 && part === "label";
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    // --- 2. Blocker 2: Leaf whole-target reveal during container part-scoped highlight ---
    const entranceFrames = [1, 4, 6, 9, 15]; // delay 0.2, dur 0.8 => unentered (mid-ramp-in), u=0.25, u=0.5, u=0.875, done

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
                  makeDelayedLeafReveal(target.groupedBar("gbars", { category: 0, series: 0 })),
                  {
                    effect: "highlight",
                    target: target.series("gbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const isLeaf00 = ct.kind === "groupedBar" && ct.categoryIndex === 0 && ct.seriesIndex === 0;
        const ent = isLeaf00 ? delayedEntranceFactorAt(t) : 1;
        const att =
          ct.kind === "groupedBar" && ct.seriesIndex === 0 && part === "shape" ? 1 : dimAt(t);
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
                  makeDelayedLeafReveal(target.stackedSegment("sbars", { category: 0, series: 0 })),
                  {
                    effect: "highlight",
                    target: target.series("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const isSeg00 =
          ct.kind === "stackedSegment" && ct.categoryIndex === 0 && ct.seriesIndex === 0;
        const ent = isSeg00 ? delayedEntranceFactorAt(t) : 1;
        const att =
          ct.kind === "stackedSegment" && ct.seriesIndex === 0 && part === "shape" ? 1 : dimAt(t);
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
                  makeDelayedLeafReveal(target.stackedSegment("sbars", { category: 0, series: 0 })),
                  {
                    effect: "highlight",
                    target: target.stackCategory("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const isSeg00 =
          ct.kind === "stackedSegment" && ct.categoryIndex === 0 && ct.seriesIndex === 0;
        const ent = isSeg00 ? delayedEntranceFactorAt(t) : 1;
        const inCat0 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 0);
        const att = inCat0 && part === "shape" ? 1 : dimAt(t);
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
                  makeDelayedLeafReveal(target.tile("tmap", { group: 0, item: 0 })),
                  {
                    effect: "highlight",
                    target: target.treemapGroup("tmap", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const isTile00 = ct.kind === "tile" && ct.groupIndex === 0 && ct.itemIndex === 0;
        const ent = isTile00 ? delayedEntranceFactorAt(t) : 1;
        const inGroup0 =
          (ct.kind === "treemapGroup" && ct.groupIndex === 0) ||
          (ct.kind === "tile" && ct.groupIndex === 0);
        const att = inGroup0 && part === "shape" ? 1 : dimAt(t);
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
                  makeDelayedLeafReveal(target.sankeyNode("snk", "n0")),
                  {
                    effect: "highlight",
                    target: target.sankeyStage("snk", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const isN0 = ct.kind === "sankeyNode" && ct.nodeId === "n0";
        const ent = isN0 ? delayedEntranceFactorAt(t) : 1;
        const inStage0 =
          (ct.kind === "sankeyStage" && ct.stageIndex === 0) ||
          (ct.kind === "sankeyNode" && (ct.nodeId === "n0" || ct.nodeId === "n1"));
        const att = inStage0 && part === "shape" ? 1 : dimAt(t);
        return ent * att;
      },
    );

    // --- 3. Blocker 3: revealChart(order: "series") on stackedTimelineBars + highlight(stackCategory(0)) & highlight(stackedSegment(0, 1)) ---
    // Series 0: [0.0, 0.8), Series 1: [0.6, 1.4). At t = 1.2s (frame 12), u_1 = 0.75, lateFade = 0.375 (NOT 0.375^2 = 0.140625!).
    const stackedGrowFrames = [2, 5, 8, 11, 12, 13, 16];

    // 3a. revealChart(order: "series") + highlight(stackCategory(0))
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
                    effect: "revealChart",
                    target: target.node("sbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.stackCategory("sbars", 0),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const ent = stackedSeriesGrowEntranceAt(t, ct, part);
        const att =
          (ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 0)
            ? 1
            : dim;
        return ent * att;
      },
    );

    // 3b. revealChart(order: "series") + highlight(stackedSegment(0, 1))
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
                    effect: "revealChart",
                    target: target.node("sbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.stackedSegment("sbars", { category: 0, series: 1 }),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const ent = stackedSeriesGrowEntranceAt(t, ct, part);
        const att =
          ct.kind === "stackedSegment" && ct.categoryIndex === 0 && ct.seriesIndex === 1 ? 1 : dim;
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
                    target: target.chartRole("vbars", "data"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.bar("vbars", 0),
                    dimOpacity: dim,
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
      (_frame, t, ct) => {
        const ent = delayedEntranceFactorAt(t);
        const att = ct.kind === "bar" && ct.categoryIndex === 0 ? 1 : dimAt(t);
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
                    target: target.series("gbars", 0, "shape"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.groupedBar("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const ent =
          ct.kind === "groupedBar" && ct.seriesIndex === 0 && part === "shape"
            ? delayedEntranceFactorAt(t)
            : 1;
        const att =
          ct.kind === "groupedBar" && ct.categoryIndex === 0 && ct.seriesIndex === 0 ? 1 : dimAt(t);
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
                    target: target.stackCategory("sbars", 1),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.series("sbars", 0),
                    dimOpacity: dim,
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
      (_frame, t, ct) => {
        const inCat1 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 1) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 1);
        const ent = inCat1 ? delayedEntranceFactorAt(t) : 1;
        const att = ct.kind === "stackedSegment" && ct.seriesIndex === 0 ? 1 : dimAt(t);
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
                    target: target.series("sbars", 1, "shape"),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.stackCategory("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const ent =
          ct.kind === "stackedSegment" && ct.seriesIndex === 1 && part === "shape"
            ? delayedEntranceFactorAt(t)
            : 1;
        const inCat0 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 0);
        const att = inCat0 && part === "shape" ? 1 : dimAt(t);
        return ent * att;
      },
    );

    // 4e. revealChart(order: "series") on groupedBars + highlight(groupedBar(0, 0))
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
                    effect: "revealChart",
                    target: target.node("gbars"),
                    order: "series",
                    staggerSec: 0.6,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.groupedBar("gbars", { category: 0, series: 0 }),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        if (ct.kind !== "groupedBar") {
          return dim;
        }
        const start = ct.seriesIndex * 0.6;
        const end = start + 0.8;
        let ent = 1;
        if (t < start) {
          ent = 0;
        } else if (t < end && (part === "label" || part === "backdrop")) {
          ent = lateFade((t - start) / 0.8, 0.6, 1.0);
        }
        const att = ct.categoryIndex === 0 && ct.seriesIndex === 0 ? 1 : dim;
        return ent * att;
      },
    );

    // 4f. stackCategory(0) (whole) <-> series(0).shape reverse cross-fade & treemap/sankey part cross-fades
    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.stackCategory("sbars", 0),
                    dimOpacity: dim,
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
                    target: target.series("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 0) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 0);
        const inBeat1 = part === "shape" && ct.kind === "stackedSegment" && ct.seriesIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.treemapGroup("tmap", 0, "shape"),
                    dimOpacity: dim,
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
                    target: target.tile("tmap", { group: 0, item: 0 }),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          part === "shape" &&
          ((ct.kind === "treemapGroup" && ct.groupIndex === 0) ||
            (ct.kind === "tile" && ct.groupIndex === 0));
        const inBeat1 = ct.kind === "tile" && ct.groupIndex === 0 && ct.itemIndex === 0;
        return lerp(dim, 1, (inBeat0 ? wOut : 0) + (inBeat1 ? wIn : 0));
      },
    );

    assertChartMatrix(
      storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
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
                    target: target.sankeyStage("snk", 0, "shape"),
                    dimOpacity: dim,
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
                    target: target.sankeyNode("snk", "n0"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const { wOut, wIn } = crossFadeWeightsAt(t);
        const inBeat0 =
          part === "shape" &&
          ((ct.kind === "sankeyStage" && ct.stageIndex === 0) ||
            (ct.kind === "sankeyNode" && (ct.nodeId === "n0" || ct.nodeId === "n1")));
        const inBeat1 = ct.kind === "sankeyNode" && ct.nodeId === "n0";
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
                    target: target.stackCategory("sbars", 1),
                    from: "none",
                    delaySec: 0.2,
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    target: target.series("sbars", 0, "shape"),
                    dimOpacity: dim,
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
      (_frame, t, ct, part) => {
        const inCat1 =
          (ct.kind === "stackCategory" && ct.categoryIndex === 1) ||
          (ct.kind === "stackedSegment" && ct.categoryIndex === 1);
        const ent = inCat1 ? delayedEntranceFactorAt(t) : 1;
        const att =
          ct.kind === "stackedSegment" && ct.seriesIndex === 0 && part === "shape" ? 1 : dimAt(t);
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
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.3 }],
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
                    target: target.node("hero"),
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
                    target: target.node("hero"),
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
                    target: target.node("hero"),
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
              actions: [{ effect: "revealChart", target: target.node("title") }],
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

function makeAllPresetsTargets(): DocumentTargets {
  const r = { x: 0, y: 0, width: 320, height: 180 };
  return {
    pages: [
      {
        page: 1,
        pageId: "p1",
        size: { width: 960, height: 540 },
        nodes: [
          {
            id: "bars-marks",
            kind: "chart",
            astPath: "bars-marks",
            rect: r,
            detail: {
              type: "chart",
              preset: "timelineBars",
              categories: ["Q1", "Q2", "Q3"],
              series: [],
              marks: [
                { markIndex: 0, kind: "referenceLine", label: "Target" },
                { markIndex: 1, kind: "growthArrow", label: "+50%" },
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
                  target: { kind: "mark", markIndex: 0 },
                  label: "Target",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "mark", markIndex: 1 },
                  label: "+50%",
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
            rect: r,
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
            id: "bridge",
            kind: "chart",
            astPath: "bridge",
            rect: r,
            detail: {
              type: "chart",
              preset: "varianceBridge",
              categories: ["Start", "Volume"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "bridgeStep", stepIndex: 0 },
                  label: "Start",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "bridgeStep", stepIndex: 1 },
                  label: "Volume",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "lines",
            kind: "chart",
            astPath: "lines",
            rect: r,
            detail: {
              type: "chart",
              preset: "multiScenarioLines",
              categories: ["24", "25", "26"],
              series: ["Base", "Upside"],
              marks: [],
              targets: [
                {
                  target: { kind: "series", seriesIndex: 0 },
                  label: "Base",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "series", seriesIndex: 1 },
                  label: "Upside",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "area",
            kind: "chart",
            astPath: "area",
            rect: r,
            detail: {
              type: "chart",
              preset: "stackedArea",
              categories: ["Q1", "Q2", "Q3", "Q4"],
              series: ["Base", "Late"],
              marks: [],
              targets: [
                {
                  target: { kind: "series", seriesIndex: 0 },
                  label: "Base",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "series", seriesIndex: 1 },
                  label: "Late",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "ff",
            kind: "chart",
            astPath: "ff",
            rect: r,
            detail: {
              type: "chart",
              preset: "footballField",
              categories: ["DCF", "Point"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "range", rangeIndex: 0 },
                  label: "DCF",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "range", rangeIndex: 1 },
                  label: "Point",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "scatter",
            kind: "chart",
            astPath: "scatter",
            rect: r,
            detail: {
              type: "chart",
              preset: "scatter",
              categories: [],
              series: ["Peers"],
              marks: [],
              targets: [
                {
                  target: { kind: "series", seriesIndex: 0 },
                  label: "Peers",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
                  label: "A",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "bubble",
            kind: "chart",
            astPath: "bubble",
            rect: r,
            detail: {
              type: "chart",
              preset: "bubble",
              categories: [],
              series: ["Regions"],
              marks: [],
              targets: [
                {
                  target: { kind: "series", seriesIndex: 0 },
                  label: "Regions",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
                  label: "US",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "pie",
            kind: "chart",
            astPath: "pie",
            rect: r,
            detail: {
              type: "chart",
              preset: "pie",
              categories: ["A", "B"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "slice", sliceIndex: 0 },
                  label: "A",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "slice", sliceIndex: 1 },
                  label: "B",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "donut-center",
            kind: "chart",
            astPath: "donut-center",
            rect: r,
            detail: {
              type: "chart",
              preset: "donut",
              categories: ["A", "B"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "slice", sliceIndex: 0 },
                  label: "A",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "slice", sliceIndex: 1 },
                  label: "B",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "donutCenter" },
                  label: "$100M",
                  hasShape: false,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "donut-plain",
            kind: "chart",
            astPath: "donut-plain",
            rect: r,
            detail: {
              type: "chart",
              preset: "donut",
              categories: ["A", "B"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "slice", sliceIndex: 0 },
                  label: "A",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "slice", sliceIndex: 1 },
                  label: "B",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
          {
            id: "tm",
            kind: "chart",
            astPath: "tm",
            rect: r,
            detail: {
              type: "chart",
              preset: "treemap",
              categories: ["Small", "Big", "Mid"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "tile", itemIndex: 0 },
                  label: "Small",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 2,
                },
                {
                  target: { kind: "tile", itemIndex: 1 },
                  label: "Big",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 0,
                },
                {
                  target: { kind: "tile", itemIndex: 2 },
                  label: "Mid",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 1,
                },
              ],
            },
          },
          {
            id: "gtm",
            kind: "chart",
            astPath: "gtm",
            rect: r,
            detail: {
              type: "chart",
              preset: "groupedTreemap",
              categories: [],
              series: ["SmallGrp", "BigGrp"],
              marks: [],
              targets: [
                {
                  target: { kind: "treemapGroup", groupIndex: 0 },
                  label: "SmallGrp",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 1,
                },
                {
                  target: { kind: "treemapGroup", groupIndex: 1 },
                  label: "BigGrp",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 0,
                },
                {
                  target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                  label: "S0",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 0,
                },
                {
                  target: { kind: "tile", groupIndex: 1, itemIndex: 0 },
                  label: "B0",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 1,
                },
                {
                  target: { kind: "tile", groupIndex: 1, itemIndex: 1 },
                  label: "B1",
                  hasShape: true,
                  hasLabel: true,
                  layoutOrder: 0,
                },
              ],
            },
          },
          {
            id: "sk",
            kind: "chart",
            astPath: "sk",
            rect: r,
            detail: {
              type: "chart",
              preset: "sankey",
              categories: [],
              series: [],
              marks: [],
              sankeyStages: [
                { stageIndex: 0, label: "Source", nodeIds: ["s0"] },
                { stageIndex: 1, label: "Mid", nodeIds: ["m0"] },
                { stageIndex: 2, label: "End", nodeIds: ["e0"] },
              ],
              targets: [
                {
                  target: { kind: "sankeyStage", stageIndex: 0 },
                  label: "Source",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyStage", stageIndex: 1 },
                  label: "Mid",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyStage", stageIndex: 2 },
                  label: "End",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyNode", nodeId: "s0" },
                  label: "S0",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyNode", nodeId: "m0" },
                  label: "M0",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyNode", nodeId: "e0" },
                  label: "E0",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "sankeyLink", sourceId: "s0", targetId: "m0" },
                  hasShape: true,
                  hasLabel: false,
                },
                {
                  target: { kind: "sankeyLink", sourceId: "m0", targetId: "e0" },
                  hasShape: true,
                  hasLabel: false,
                },
                {
                  target: { kind: "sankeyLink", sourceId: "s0", targetId: "e0" },
                  hasShape: true,
                  hasLabel: false,
                },
              ],
            },
          },
        ],
      },
    ],
  };
}

describe("polymorphic revealChart kinematics across all 17 presets, Sankey skip-stage timing, and auto-late-fade marks (Scenarios 5–6)", () => {
  const allTargets = makeAllPresetsTargets();
  const fps20 = { widthPx: 1280, heightPx: 720, fps: 20 };

  it("emits exact per-preset kinematics for stackedArea, lines, footballField, scatter, bubble, pie, donut, treemap, and groupedTreemap and settles to {}", () => {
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
                  effect: "revealChart",
                  target: target.node("hbars"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("bridge"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("area"),
                  durationSec: 0.6,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("lines"),
                  durationSec: 0.5,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("ff"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("scatter"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("bubble"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("pie"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("donut-center"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("donut-plain"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("tm"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
                {
                  effect: "revealChart",
                  target: target.node("gtm"),
                  durationSec: 0.4,
                  staggerSec: 0.1,
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets: allTargets, video: fps20 });

    // t = 0.2s (frame 4): mid-animation inspection
    const f4 = tl.stateAt(4);
    expect(f4.type).toBe("frame");
    if (f4.type === "frame") {
      assertNoDuplicateOverrideTargets(f4.state);
      const m = new Map((f4.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));

      // ChartRole::Chrome never suppressed
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "area", role: "chrome" })),
      ).toBeUndefined();

      // stackedArea: wipe bounds "plotBox" on shape & stroke, lateFade [0.85, 1.0] -> 0 at u=1/3
      const areaS0Shape = m.get(
        frameTargetKey({
          type: "chart",
          id: "area",
          target: { kind: "series", seriesIndex: 0 },
          part: "shape",
        }),
      );
      const areaS0Stroke = m.get(
        frameTargetKey({
          type: "chart",
          id: "area",
          target: { kind: "series", seriesIndex: 0 },
          part: "stroke",
        }),
      );
      expect(areaS0Shape?.wipe?.bounds).toBe("plotBox");
      expect(areaS0Shape?.wipe?.progress).toBeCloseTo(easeOutCubic(0.2 / 0.6), 10);
      expect(areaS0Stroke?.wipe?.bounds).toBe("plotBox");
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "area",
            target: { kind: "series", seriesIndex: 0 },
            part: "leader",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "area",
            target: { kind: "series", seriesIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "area",
            target: { kind: "series", seriesIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);

      // horizontalBars & varianceBridge: label & backdrop held at 0 at u = 0.5 (< 0.6)
      const hbar0Shape = m.get(
        frameTargetKey({
          type: "chart",
          id: "hbars",
          target: { kind: "bar", categoryIndex: 0 },
          part: "shape",
        }),
      );
      expect(hbar0Shape?.transform?.scaleX).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(hbar0Shape?.transform?.anchor).toEqual({ type: "baseline" });
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "hbars",
            target: { kind: "bar", categoryIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "hbars",
            target: { kind: "bar", categoryIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "bridge",
            target: { kind: "bridgeStep", stepIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "bridge",
            target: { kind: "bridgeStep", stepIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);

      // multiScenarioLines: strokeReveal on stroke, lateFade on leader/label/backdrop
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "lines",
            target: { kind: "series", seriesIndex: 0 },
            part: "stroke",
          }),
        )?.strokeReveal?.progress,
      ).toBeCloseTo(easeOutCubic(0.4), 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "lines",
            target: { kind: "series", seriesIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);

      // footballField: Range 0 at u = 0.5 -> shape scaleX (center), marker scaled [0.35, 1.0];
      // Range 1 at u = 0.25 (< 0.35) -> marker opacity 0!
      const ff0Shape = m.get(
        frameTargetKey({
          type: "chart",
          id: "ff",
          target: { kind: "range", rangeIndex: 0 },
          part: "shape",
        }),
      );
      expect(ff0Shape?.transform?.scaleX).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(ff0Shape?.transform?.anchor).toBeUndefined();
      const ff0Marker = m.get(
        frameTargetKey({
          type: "chart",
          id: "ff",
          target: { kind: "range", rangeIndex: 0 },
          part: "marker",
        }),
      );
      expect(ff0Marker?.transform?.scaleX).toBeCloseTo(easeOutCubic((0.5 - 0.35) / 0.65), 10);
      expect(ff0Marker?.transform?.scaleY).toBeCloseTo(easeOutCubic((0.5 - 0.35) / 0.65), 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "ff",
            target: { kind: "range", rangeIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "ff",
            target: { kind: "range", rangeIndex: 1 },
            part: "marker",
          }),
        )?.opacity,
      ).toBe(0);

      // scatter animates `marker`; bubble animates `shape`; both late-fade `label` and `backdrop`
      const scMarker = m.get(
        frameTargetKey({
          type: "chart",
          id: "scatter",
          target: { kind: "series", seriesIndex: 0 },
          part: "marker",
        }),
      );
      expect(scMarker?.transform?.scaleX).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(scMarker?.opacity).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "scatter",
            target: { kind: "series", seriesIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
      const bubShape = m.get(
        frameTargetKey({
          type: "chart",
          id: "bubble",
          target: { kind: "series", seriesIndex: 0 },
          part: "shape",
        }),
      );
      expect(bubShape?.transform?.scaleX).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(bubShape?.opacity).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "bubble",
            target: { kind: "series", seriesIndex: 0 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);

      // pie/donut: Slice 0 at u = 0.5 -> leader StrokeReveal starts; Slice 1 at u = 0.25 -> leader opacity 0
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "pie",
            target: { kind: "slice", sliceIndex: 0 },
            part: "leader",
          }),
        )?.strokeReveal?.progress,
      ).toBeCloseTo(0, 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "pie",
            target: { kind: "slice", sliceIndex: 1 },
            part: "leader",
          }),
        )?.opacity,
      ).toBe(0);
      // donut-center: DonutCenter @ slot 2 starts at 0.2s (u=0 -> scale 0.85, opacity 0)
      const dcLabel = m.get(
        frameTargetKey({
          type: "chart",
          id: "donut-center",
          target: { kind: "donutCenter" },
          part: "label",
        }),
      );
      expect(dcLabel?.transform?.scaleX).toBeCloseTo(0.85, 10);
      expect(dcLabel?.opacity).toBe(0);
      // donut-plain: zero DonutCenter overrides ever emitted
      expect(
        (f4.state.overrides ?? []).some(
          (o) =>
            o.target.type === "chart" &&
            o.target.id === "donut-plain" &&
            o.target.target.kind === "donutCenter",
        ),
      ).toBe(false);

      // treemap reveals in layoutOrder: item 1 (rank 0, u=0.5), item 2 (rank 1, u=0.25), item 0 (rank 2, u=0)
      const tm1 = m.get(
        frameTargetKey({
          type: "chart",
          id: "tm",
          target: { kind: "tile", itemIndex: 1 },
          part: "shape",
        }),
      );
      const tm2 = m.get(
        frameTargetKey({
          type: "chart",
          id: "tm",
          target: { kind: "tile", itemIndex: 2 },
          part: "shape",
        }),
      );
      expect(tm1?.opacity).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(tm2?.opacity).toBeCloseTo(easeOutCubic(0.25), 10);
      expect(tm1?.opacity).toBeGreaterThan(tm2?.opacity ?? 0);

      // groupedTreemap: TreemapGroup NEVER receives any transform override!
      for (const ov of f4.state.overrides ?? []) {
        if (
          ov.target.type === "chart" &&
          ov.target.id === "gtm" &&
          ov.target.target.kind === "treemapGroup"
        ) {
          expect(ov.transform).toBeUndefined();
        }
      }
      // Group 1 (rank 0, slot 0, u=0.5) has shape opacity > 0; Group 0 (rank 1, slot 2, u=0) has opacity 0
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gtm",
            target: { kind: "treemapGroup", groupIndex: 1 },
            part: "shape",
          }),
        )?.opacity,
      ).toBeCloseTo(easeOutCubic(0.5), 10);
    }

    // Late-fade ramp verification:
    // t = 0.30s (frame 6): 0.4s slot-0 items are at u = 0.75 -> lateFade(0.75, 0.6, 1.0) = 0.375
    const f6 = tl.stateAt(6);
    expect(f6.type).toBe("frame");
    if (f6.type === "frame") {
      const m6 = new Map((f6.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedLate06 = lateFade(0.75, 0.6, 1.0);
      for (const [id, tgt] of [
        ["hbars", { kind: "bar", categoryIndex: 0 } as const],
        ["bridge", { kind: "bridgeStep", stepIndex: 0 } as const],
        ["ff", { kind: "range", rangeIndex: 0 } as const],
        ["scatter", { kind: "series", seriesIndex: 0 } as const],
        ["bubble", { kind: "series", seriesIndex: 0 } as const],
      ] as const) {
        expect(
          m6.get(frameTargetKey({ type: "chart", id, target: tgt, part: "label" }))?.opacity,
        ).toBeCloseTo(expectedLate06, 10);
        expect(
          m6.get(frameTargetKey({ type: "chart", id, target: tgt, part: "backdrop" }))?.opacity,
        ).toBeCloseTo(expectedLate06, 10);
      }
    }

    // t = 0.55s (frame 11): stackedArea (0.6s) is at u = 0.55/0.60 -> lateFade(u, 0.85, 1.0) on leader/label/backdrop
    const f11 = tl.stateAt(11);
    expect(f11.type).toBe("frame");
    if (f11.type === "frame") {
      const m11 = new Map((f11.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedAreaLate = lateFade(0.55 / 0.6, 0.85, 1.0);
      for (const part of ["leader", "label", "backdrop"] as const) {
        expect(
          m11.get(
            frameTargetKey({
              type: "chart",
              id: "area",
              target: { kind: "series", seriesIndex: 0 },
              part,
            }),
          )?.opacity,
        ).toBeCloseTo(expectedAreaLate, 10);
      }
    }

    // Settled frame (t = 1.9s, frame 38): exact `{}`
    const f38 = tl.stateAt(38);
    expect(f38.type).toBe("frame");
    if (f38.type === "frame") {
      expect(f38.state).toEqual({});
    }
  });

  it("handles Sankey skip-stage link windows, staggerSec=0 without NaN, true maxEndSec, ATTENTION_BEFORE_ENTRANCE, and standalone sub-targets", () => {
    // 3-stage Sankey: stageDur = 0.30, flowGap = 0.25 -> stage 0 [0, 0.3], link 0->1 [0.3, 0.55],
    // stage 1 [0.55, 0.85], link 1->2 [0.85, 1.10], skip-stage link 0->2 [0.3, 1.10], stage 2 [1.10, 1.40].
    // True maxEndSec = 1.40s!
    const sbSankey = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              // 1.0s beat > generic `2 * 0.25 + 0.30 = 0.80s` but < true `stageEnd(2) = 1.40s` -> ACTION_EXCEEDS_BEAT!
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                { effect: "revealChart", target: target.node("sk") },
                // Highlight stage 1 at 0.2s (< stageStart(1) = 0.55s) -> ATTENTION_BEFORE_ENTRANCE
                { effect: "highlight", target: target.sankeyStage("sk", 1), delaySec: 0.2 },
                // Highlight skip link 0->2 at 0.1s (< stageEnd(0) = 0.30s) -> ATTENTION_BEFORE_ENTRANCE
                {
                  effect: "highlight",
                  target: target.sankeyLink("sk", { sourceId: "s0", targetId: "e0" }),
                  delaySec: 0.1,
                },
              ],
            },
            { durationSec: 1.0, pauseAfter: 0 },
          ],
        }),
      ],
    });
    const audit = auditVideoTimeline({ storyboard: sbSankey, targets: allTargets, video: fps20 });
    expect(audit.hasErrors).toBe(false);
    expect(audit.diagnostics.some((d) => d.code === "ACTION_EXCEEDS_BEAT")).toBe(true);
    expect(audit.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE")).toHaveLength(2);

    // Inspect exact skip-stage link wipe progress at t = 0.70s (frame 14):
    // link 0->2 runs [0.30, 1.10] -> u = 0.40 / 0.80 = 0.50 -> wipe progress = easeInOutCubic(0.5) = 0.5, bounds omitted!
    const sbClean = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.6,
              pauseAfter: 0,
              actions: [{ effect: "revealChart", target: target.node("sk") }],
            },
          ],
        }),
      ],
    });
    const tl = solveVideoTimeline({ storyboard: sbClean, targets: allTargets, video: fps20 });
    const f14 = tl.stateAt(14); // t = 0.70s
    expect(f14.type).toBe("frame");
    if (f14.type === "frame") {
      const m = new Map((f14.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const skipLinkOv = m.get(
        frameTargetKey({
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "s0", targetId: "e0" },
          part: "shape",
        }),
      );
      expect(skipLinkOv?.wipe?.progress).toBeCloseTo(0.5, 10);
      expect(Object.keys(skipLinkOv?.wipe ?? {})).toEqual(["progress"]);
      expect(Object.hasOwn(skipLinkOv?.wipe ?? {}, "bounds")).toBe(false);

      // Stage 1 is at u = (0.70 - 0.55) / 0.30 = 0.5: gates shape, leader, backdrop, label!
      const st1Shape = m.get(
        frameTargetKey({
          type: "chart",
          id: "sk",
          target: { kind: "sankeyStage", stageIndex: 1 },
          part: "shape",
        }),
      );
      expect(st1Shape?.transform?.scaleY).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sk",
            target: { kind: "sankeyStage", stageIndex: 1 },
            part: "leader",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sk",
            target: { kind: "sankeyStage", stageIndex: 1 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "sk",
            target: { kind: "sankeyStage", stageIndex: 1 },
            part: "label",
          }),
        )?.opacity,
      ).toBe(0);
    }
    const f30 = tl.stateAt(30); // t = 1.50s >= 1.40s -> exact `{}`
    expect(f30.type === "frame" && Object.keys(f30.state).length === 0).toBe(true);

    // Zero-gap Sankey (`staggerSec: 0`): adjacent link snaps cleanly at stageEnd(0)=0.30s without NaN;
    // skip-stage link 0->2 wipes across [0.30, 0.60].
    const sbZeroGap = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.2,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("sk"),
                  durationSec: 0.3,
                  staggerSec: 0,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlZero = solveVideoTimeline({ storyboard: sbZeroGap, targets: allTargets, video: fps20 });
    const zBefore = tlZero.stateAt(5); // t = 0.25s < 0.30s -> adjacent link hidden
    const zAt = tlZero.stateAt(6); // t = 0.30s -> adjacent link visible, skip link at u = 0
    const zMid = tlZero.stateAt(9); // t = 0.45s -> skip link at u = 0.5
    expect(zBefore.type).toBe("frame");
    expect(zAt.type).toBe("frame");
    expect(zMid.type).toBe("frame");
    if (zBefore.type === "frame" && zAt.type === "frame" && zMid.type === "frame") {
      const link01Key = frameTargetKey({
        type: "chart",
        id: "sk",
        target: { kind: "sankeyLink", sourceId: "s0", targetId: "m0" },
      });
      const link02ShapeKey = frameTargetKey({
        type: "chart",
        id: "sk",
        target: { kind: "sankeyLink", sourceId: "s0", targetId: "e0" },
        part: "shape",
      });
      expect(
        new Map((zBefore.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o])).get(
          link01Key,
        )?.opacity,
      ).toBe(0);
      expect(
        new Map((zAt.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o])).get(
          link01Key,
        ),
      ).toBeUndefined();
      expect(
        new Map((zMid.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o])).get(
          link02ShapeKey,
        )?.wipe?.progress,
      ).toBeCloseTo(0.5, 10);
    }

    // Standalone sankeyLink, sankeyStage, and sankeyNode sub-targets animate over itemDurationSec (0.4s)
    const sbSubLink = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyLink("sk", { sourceId: "s0", targetId: "e0" }),
                  durationSec: 0.4,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlSub = solveVideoTimeline({ storyboard: sbSubLink, targets: allTargets, video: fps20 });
    const subMid = tlSub.stateAt(4); // t = 0.20s -> u = 0.5 -> easeInOutCubic(0.5) = 0.5
    const subDone = tlSub.stateAt(8); // t = 0.40s -> resting `{}`
    expect(subMid.type).toBe("frame");
    expect(subDone.type).toBe("frame");
    if (subMid.type === "frame" && subDone.type === "frame") {
      expect(subMid.state.overrides?.[0]?.wipe).toEqual({ progress: 0.5 });
      expect(subDone.state).toEqual({});
    }

    for (const [subSelector, subChartTarget] of [
      [target.sankeyStage("sk", 1), { kind: "sankeyStage", stageIndex: 1 } as const],
      [target.sankeyNode("sk", "m0"), { kind: "sankeyNode", nodeId: "m0" } as const],
    ] as const) {
      const sbSub = storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 0.6,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "revealChart",
                    target: subSelector,
                    durationSec: 0.4,
                  },
                ],
              },
            ],
          }),
        ],
      });
      const tlSubNode = solveVideoTimeline({
        storyboard: sbSub,
        targets: allTargets,
        video: fps20,
      });
      const uHalf = tlSubNode.stateAt(4); // t = 0.20s -> u = 0.5: lateFade(0.5, 0.5, 1.0) === 0
      const uThreeQuarter = tlSubNode.stateAt(6); // t = 0.30s -> u = 0.75: lateFade(0.75, 0.5, 1.0) === 0.5
      const uComplete = tlSubNode.stateAt(8); // t = 0.40s -> resting `{}`
      expect(uHalf.type).toBe("frame");
      expect(uThreeQuarter.type).toBe("frame");
      expect(uComplete.type).toBe("frame");
      if (uHalf.type === "frame" && uThreeQuarter.type === "frame" && uComplete.type === "frame") {
        const mHalf = new Map(
          (uHalf.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
        );
        const halfShape = mHalf.get(
          frameTargetKey({ type: "chart", id: "sk", target: subChartTarget, part: "shape" }),
        );
        expect(halfShape?.transform?.scaleY).toBeCloseTo(easeOutCubic(0.5), 10);
        expect(halfShape?.opacity).toBeCloseTo(easeOutCubic(0.5), 10);
        for (const part of ["leader", "backdrop", "label"] as const) {
          expect(
            mHalf.get(frameTargetKey({ type: "chart", id: "sk", target: subChartTarget, part }))
              ?.opacity,
          ).toBe(0);
        }

        const mThreeQuarter = new Map(
          (uThreeQuarter.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
        );
        const tqShape = mThreeQuarter.get(
          frameTargetKey({ type: "chart", id: "sk", target: subChartTarget, part: "shape" }),
        );
        expect(tqShape?.transform?.scaleY).toBeCloseTo(easeOutCubic(0.75), 10);
        expect(tqShape?.opacity).toBeCloseTo(easeOutCubic(0.75), 10);
        for (const part of ["leader", "backdrop", "label"] as const) {
          expect(
            mThreeQuarter.get(
              frameTargetKey({ type: "chart", id: "sk", target: subChartTarget, part }),
            )?.opacity,
          ).toBeCloseTo(lateFade(0.75, 0.5, 1.0), 10);
        }

        expect(uComplete.state).toEqual({});
      }
    }
  });

  it("handles ChartRole::Mark auto-late-fade ownership, yielding, ATTENTION_BEFORE_ENTRANCE, and 5-tier mark spotlight (Scenario 6)", () => {
    // 3 bars: durationSec = 0.5, staggerSec = 0.1 -> maxEndSec = 0.7s, fadeStart = 0.7 - 0.4 * 0.5 = 0.5s.
    // (a) Both marks unowned + simultaneous highlight(mark 0, dimOpacity: 0.25) during fade:
    const sbA = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 0.7, // exact maxEndSec -> must NOT emit ACTION_EXCEEDS_BEAT!
              pauseAfter: 0.3,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("bars-marks"),
                  durationSec: 0.5,
                  staggerSec: 0.1,
                },
                {
                  effect: "highlight",
                  target: target.mark("bars-marks", 0),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const auditA = auditVideoTimeline({ storyboard: sbA, targets: allTargets, video: fps20 });
    expect(auditA.hasErrors).toBe(false);
    expect(auditA.diagnostics.filter((d) => d.code === "ACTION_EXCEEDS_BEAT")).toEqual([]);
    expect(auditA.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE")).toEqual([]);

    const tlA = solveVideoTimeline({ storyboard: sbA, targets: allTargets, video: fps20 });
    const f4 = tlA.stateAt(4); // t = 0.2s < fadeStart (0.5s): both marks hidden at 0
    const f12 = tlA.stateAt(12); // t = 0.6s (midpoint of [0.5, 0.7] -> alpha = 0.5; spotlight settled at W=1)
    expect(f4.type).toBe("frame");
    expect(f12.type).toBe("frame");
    if (f4.type === "frame" && f12.type === "frame") {
      const m4 = new Map((f4.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m4.get(
          frameTargetKey({
            type: "chart",
            id: "bars-marks",
            target: { kind: "mark", markIndex: 0 },
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        m4.get(
          frameTargetKey({
            type: "chart",
            id: "bars-marks",
            target: { kind: "mark", markIndex: 1 },
          }),
        )?.opacity,
      ).toBe(0);

      const m12 = new Map((f12.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m12.get(frameTargetKey({ type: "chartRole", id: "bars-marks", role: "mark" }))?.opacity,
      ).toBeCloseTo(0.25, 10);
      expect(
        m12.get(
          frameTargetKey({
            type: "chart",
            id: "bars-marks",
            target: { kind: "mark", markIndex: 0 },
          }),
        )?.opacity,
      ).toBeCloseTo(0.5, 10);
      expect(
        m12.get(
          frameTargetKey({
            type: "chart",
            id: "bars-marks",
            target: { kind: "mark", markIndex: 1 },
          }),
        )?.opacity,
      ).toBeCloseTo(0.125, 10);
    }

    // (b) Beat 1 revealChart + highlight(mark 1), Beat 2 draw(mark 1):
    //     mark 1 yields with zero DUPLICATE_ENTRANCE; Beat 1 emits ATTENTION_BEFORE_ENTRANCE on mark 1;
    //     mark 0 still auto-late-fades in Beat 1!
    const sbB = storyboard({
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
                  effect: "revealChart",
                  target: target.node("bars-marks"),
                  durationSec: 0.5,
                  staggerSec: 0.1,
                },
                { effect: "highlight", target: target.mark("bars-marks", 1) },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "draw", target: target.mark("bars-marks", 1) }],
            },
          ],
        }),
      ],
    });
    const auditB = auditVideoTimeline({ storyboard: sbB, targets: allTargets, video: fps20 });
    expect(auditB.hasErrors).toBe(false);
    expect(auditB.diagnostics.filter((d) => d.code === "DUPLICATE_ENTRANCE")).toEqual([]);
    expect(auditB.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE")).toHaveLength(
      1,
    );

    // Part-scoped mark entrance `draw(mark(1, "stroke"))` also causes auto-mark 1 to yield cleanly!
    const sbBPart = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "revealChart", target: target.node("bars-marks") }],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "draw", target: target.mark("bars-marks", 1, "stroke") }],
            },
          ],
        }),
      ],
    });
    const auditBPart = auditVideoTimeline({
      storyboard: sbBPart,
      targets: allTargets,
      video: fps20,
    });
    expect(auditBPart.hasErrors).toBe(false);
    expect(auditBPart.diagnostics.filter((d) => d.code === "DUPLICATE_ENTRANCE")).toEqual([]);

    // (c) Beat 2 reveal(chartRole("mark")): both marks yield cleanly!
    const sbC = storyboard({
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
                  effect: "revealChart",
                  target: target.node("bars-marks"),
                  durationSec: 0.5,
                  staggerSec: 0.1,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "reveal", target: target.chartRole("bars-marks", "mark") }],
            },
          ],
        }),
      ],
    });
    const auditC = auditVideoTimeline({ storyboard: sbC, targets: allTargets, video: fps20 });
    expect(auditC.hasErrors).toBe(false);
    expect(auditC.diagnostics.filter((d) => d.code === "DUPLICATE_ENTRANCE")).toEqual([]);
    const tlC = solveVideoTimeline({ storyboard: sbC, targets: allTargets, video: fps20 });
    const cAt06 = tlC.stateAt(12); // t = 0.6s: Beat 2 chartRole("mark") hasn't entered -> chartRole("mark") opacity 0, no individual mark overrides
    expect(cAt06.type).toBe("frame");
    if (cAt06.type === "frame") {
      expect(
        (cAt06.state.overrides ?? []).some(
          (o) => o.target.type === "chart" && o.target.target.kind === "mark",
        ),
      ).toBe(false);
      expect(
        (cAt06.state.overrides ?? []).find(
          (o) => o.target.type === "chartRole" && o.target.role === "mark",
        )?.opacity,
      ).toBe(0);
    }

    // (d) Beat 0 highlights mark 0 before Beat 1 revealChart -> ATTENTION_BEFORE_ENTRANCE!
    const sbD = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 0.5,
              pauseAfter: 0,
              actions: [{ effect: "highlight", target: target.mark("bars-marks", 0) }],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "revealChart", target: target.node("bars-marks") }],
            },
          ],
        }),
      ],
    });
    const auditD = auditVideoTimeline({ storyboard: sbD, targets: allTargets, video: fps20 });
    expect(auditD.hasErrors).toBe(false);
    expect(auditD.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE")).toHaveLength(
      1,
    );

    // (e) Sub-target revealChart never auto-owns marks!
    const sbE = storyboard({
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
                  effect: "revealChart",
                  target: target.bar("bars-marks", 0),
                  delaySec: 0.2,
                  durationSec: 0.4,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlE = solveVideoTimeline({ storyboard: sbE, targets: allTargets, video: fps20 });
    const eAt0 = tlE.stateAt(0);
    expect(eAt0.type).toBe("frame");
    if (eAt0.type === "frame") {
      expect(
        (eAt0.state.overrides ?? []).some(
          (o) => o.target.type === "chart" && o.target.target.kind === "mark",
        ),
      ).toBe(false);
    }
  });

  it("computes caption-safe camera framing, automatic slot pinning, piecewise continuous A->B pans, interrupted releases, FrameRun dedup, warnings, and zoomed transitions (Scenarios 6 & 7)", () => {
    const pageW = 960;
    const pageH = 540;
    const aspect = pageW / pageH;
    const fps10 = { widthPx: 960, heightPx: 540, fps: 10 };

    const makeTargets = (slotRect?: {
      x: number;
      y: number;
      width: number;
      height: number;
    }): DocumentTargets => ({
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "card-a",
              kind: "box",
              astPath: "a",
              rect: { x: 60, y: 120, width: 320, height: 180 },
            },
            {
              id: "card-b",
              kind: "box",
              astPath: "b",
              rect: { x: 560, y: 140, width: 300, height: 180 },
            },
            {
              id: "full-bg",
              kind: "box",
              astPath: "bg",
              rect: { x: 0, y: 0, width: pageW, height: pageH },
            },
            ...(slotRect !== undefined
              ? [
                  {
                    id: "cap-slot",
                    kind: "box" as const,
                    astPath: "cap",
                    rect: slotRect,
                    textFillSlot: {
                      innerRect: {
                        x: slotRect.x + 8,
                        y: slotRect.y + 4,
                        width: slotRect.width - 16,
                        height: slotRect.height - 8,
                      },
                    },
                  },
                ]
              : []),
          ],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "next-card",
              kind: "box",
              astPath: "n",
              rect: { x: 100, y: 100, width: 300, height: 200 },
            },
          ],
        },
      ],
    });

    const assertValidCameraRect = (r: {
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    }): void => {
      expect(r.x).toBeGreaterThanOrEqual(0);
      expect(r.y).toBeGreaterThanOrEqual(0);
      expect(r.width).toBeGreaterThan(0);
      expect(r.height).toBeGreaterThan(0);
      expect(r.x + r.width).toBeLessThanOrEqual(pageW + 1e-6);
      expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
      expect(Math.abs(r.width / r.height - aspect)).toBeLessThan(1e-6);
    };

    // 1. Caption-safe framing for bottom slot (y=470, h=56 -> safe band [0, 470]) vs top slot (y=14, h=56 -> [70, 540]) vs sidecar/none.
    const bottomTargets = makeTargets({ x: 80, y: 470, width: 800, height: 56 });
    const topTargets = makeTargets({ x: 80, y: 14, width: 800, height: 56 });

    const bottomTl = solveVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "slot", target: "cap-slot", fit: "fixed", hideWhenEmpty: true },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                caption: "Line 1 caption",
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), until: "sceneEnd" }],
              },
              {
                // Silent beat: empty caption (opacity: 0), MUST still keep pinnedNodes: ["cap-slot"] and identical camera rect!
                durationSec: 1.0,
                pauseAfter: 0,
              },
            ],
          }),
        ],
      }),
      targets: bottomTargets,
      video: fps10,
    });
    const bottomHold1 = bottomTl.stateAt(8); // t=0.8s (after 0.6s ramp)
    const bottomHoldSilent = bottomTl.stateAt(15); // t=1.5s (silent beat)
    expect(bottomHold1.type).toBe("frame");
    expect(bottomHoldSilent.type).toBe("frame");
    if (bottomHold1.type === "frame" && bottomHoldSilent.type === "frame") {
      const cam = bottomHold1.state.camera;
      expect(cam).toBeDefined();
      if (cam !== undefined) {
        assertValidCameraRect(cam.rect);
        expect(cam.pinnedNodes).toEqual(["cap-slot"]);
        // Verify padded card-a [36..404, 96..324] maps into screen safe band [0, 470]!
        const zoom = pageW / cam.rect.width;
        expect(zoom).toBeLessThanOrEqual(3.5 + 1e-9);
        const screenTop = (96 - cam.rect.y) * zoom;
        const screenBottom = (324 - cam.rect.y) * zoom;
        expect(screenTop).toBeGreaterThanOrEqual(-1e-6);
        expect(screenBottom).toBeLessThanOrEqual(470 + 1e-6);
      }
      // Silent beat keeps identical camera rect and pinnedNodes, with opacity: 0 on cap-slot!
      expect(bottomHoldSilent.state.camera).toEqual(bottomHold1.state.camera);
      expect(
        bottomHoldSilent.state.overrides?.find(
          (o) => o.target.type === "node" && o.target.id === "cap-slot",
        )?.opacity,
      ).toBe(0);
    }

    // Top slot safe band [70, 540]
    const topTl = solveVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "slot", target: "cap-slot", fit: "hug" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), until: "sceneEnd" }],
              },
            ],
          }),
        ],
      }),
      targets: topTargets,
      video: fps10,
    });
    const topHold = topTl.stateAt(8);
    expect(topHold.type).toBe("frame");
    if (topHold.type === "frame" && topHold.state.camera !== undefined) {
      const cam = topHold.state.camera;
      assertValidCameraRect(cam.rect);
      expect(cam.pinnedNodes).toEqual(["cap-slot"]);
      const zoom = pageW / cam.rect.width;
      const screenTop = (96 - cam.rect.y) * zoom;
      const screenBottom = (324 - cam.rect.y) * zoom;
      expect(screenTop).toBeGreaterThanOrEqual(70 - 1e-6);
      expect(screenBottom).toBeLessThanOrEqual(540 + 1e-6);
    }

    // Sidecar / none mode omits pinnedNodes; full-page target omits FrameState.camera completely.
    const sidecarFullTl = solveVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "sidecar" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), until: "sceneEnd" }],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("full-bg"), durationSec: 0.4 }],
              },
            ],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    const sidecarZoomed = sidecarFullTl.stateAt(8);
    const sidecarZoomedOut = sidecarFullTl.stateAt(16); // after 0.4s zoom-out to full-bg
    expect(sidecarZoomed.type).toBe("frame");
    expect(sidecarZoomedOut.type).toBe("frame");
    if (sidecarZoomed.type === "frame" && sidecarZoomedOut.type === "frame") {
      expect(sidecarZoomed.state.camera).toBeDefined();
      expect(sidecarZoomed.state.camera?.pinnedNodes).toBeUndefined();
      // Explicit zoom to full-page smoothly returns to resting `{}` with camera omitted!
      expect(sidecarZoomedOut.state).toEqual({});
    }
    // Mid-zoom-out frame at t=1.2s is strictly between card-a rect and full page!
    const sidecarMidOut = sidecarFullTl.stateAt(12);
    if (
      sidecarZoomed.type === "frame" &&
      sidecarMidOut.type === "frame" &&
      sidecarZoomed.state.camera !== undefined &&
      sidecarMidOut.state.camera !== undefined
    ) {
      expect(sidecarMidOut.state.camera.rect.width).toBeGreaterThan(
        sidecarZoomed.state.camera.rect.width,
      );
      expect(sidecarMidOut.state.camera.rect.width).toBeLessThan(pageW);
    }

    // 2. Single zoom (`until: "nextBeat"`): easeInOutCubic geometric scale, static-hold FrameRun dedup,
    //    smooth release over `defaults.releaseDurationSec`, and final-beat release before transitionStartSec.
    const singleZoomTl = solveVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "fade", durationSec: 0.3 },
            beats: [
              {
                durationSec: 1.2,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    durationSec: 0.6,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Unzoomed beat: releases [1.2, 1.6], then rests [1.6, 2.2]
                durationSec: 1.0,
                pauseAfter: 0,
              },
              {
                // Final beat with until: "nextBeat": zooms [2.2, 2.6], holds, releases [3.1, 3.5] before transition [3.5, 3.8]
                durationSec: 1.3,
                pauseAfter: 0.3,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    // Frame 0 (t=0) is unzoomed `{}`.
    const sz0 = singleZoomTl.stateAt(0);
    expect(sz0.type === "frame" && sz0.state.camera === undefined).toBe(true);
    // Frame 3 (t=0.3s, u=0.5, easeInOutCubic(0.5)=0.5): geometric midpoint sqrt(pageW * targetW)!
    const szMid = singleZoomTl.stateAt(3);
    const szHold = singleZoomTl.stateAt(8);
    if (
      szMid.type === "frame" &&
      szHold.type === "frame" &&
      szMid.state.camera !== undefined &&
      szHold.state.camera !== undefined
    ) {
      assertValidCameraRect(szMid.state.camera.rect);
      const expectedGeomW = Math.sqrt(pageW * szHold.state.camera.rect.width);
      expect(Math.abs(szMid.state.camera.rect.width - expectedGeomW)).toBeLessThan(1e-6);
    }
    // Static hold frames [6..12] coalesce into a single static-hold FrameRun!
    const holdRun = singleZoomTl.renderPlan.find(
      (r) => r.startFrame === 6 && r.unit.type === "frame",
    );
    expect(holdRun?.isStaticHold).toBe(true);
    expect(holdRun?.repeatCount).toBe(7); // frames 6,7,8,9,10,11,12 (t=1.2 snaps to startSec of release = fromRect = R_A!)
    // Release mid frame 14 (t=1.4s) is strictly between hold width and pageW; frame 16 (t=1.6s) omits camera!
    const szRelMid = singleZoomTl.stateAt(14);
    const szRelDone = singleZoomTl.stateAt(16);
    expect(szRelMid.type === "frame" && szRelMid.state.camera !== undefined).toBe(true);
    expect(szRelDone.type === "frame" && szRelDone.state.camera === undefined).toBe(true);
    // Outgoing transition at frame 35 (t=3.5s) omits fromState because final-beat until:"nextBeat" released cleanly!
    const szTr = singleZoomTl.stateAt(35);
    expect(szTr.type).toBe("transition");
    if (szTr.type === "transition") {
      expect(szTr.transition.fromState).toBeUndefined();
    }

    // 3. Consecutive zoom beats A -> B:
    //    (a) until:"nextBeat" + delaySec:0 pans directly R_A -> R_B with zero zoom-out bounce.
    //    (b) mid-release delaySec:0.2 (releaseDurationSec=0.4) transitions continuously from mid-release pose.
    //    (c) until:"sceneEnd" preserves fromState.camera across outgoing slide/fade transition even with empty overrides!
    const panTl = solveVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "none" },
        defaults: { releaseDurationSec: 0.4 },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "slide", direction: "left", durationSec: 0.3 },
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Immediate A -> B pan (delaySec: 0)
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    durationSec: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
              {
                // Interrupted release: beat 1 releases [2.0, 2.4], beat 2 zooms back to card-a at t=2.2 (delaySec: 0.2)!
                durationSec: 1.0,
                pauseAfter: 0.3,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("card-a"),
                    delaySec: 0.2,
                    durationSec: 0.4,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });

    const poseA = panTl.stateAt(6);
    const poseB = panTl.stateAt(16);
    expect(poseA.type === "frame" && poseB.type === "frame").toBe(true);
    if (
      poseA.type === "frame" &&
      poseB.type === "frame" &&
      poseA.state.camera !== undefined &&
      poseB.state.camera !== undefined
    ) {
      const maxABWidth = Math.max(poseA.state.camera.rect.width, poseB.state.camera.rect.width);
      // Every frame during direct A -> B pan [10..14] must stay <= max(wA, wB) (zero zoom-out bounce!)
      for (let f = 10; f <= 14; f += 1) {
        const u = panTl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame" && u.state.camera !== undefined) {
          assertValidCameraRect(u.state.camera.rect);
          expect(u.state.camera.rect.width).toBeLessThanOrEqual(maxABWidth + 1e-6);
        }
      }
      // Mid-release interruption at frame 21 (t=2.1, releasing), frame 22 (t=2.2, exact handoff), frame 23 (zooming to A)
      const f21 = panTl.stateAt(21);
      const f22 = panTl.stateAt(22);
      const f23 = panTl.stateAt(23);
      if (
        f21.type === "frame" &&
        f22.type === "frame" &&
        f23.type === "frame" &&
        f21.state.camera !== undefined &&
        f22.state.camera !== undefined &&
        f23.state.camera !== undefined
      ) {
        // At t=2.1 width is growing toward pageW; at t=2.2 it reaches mid-release width sqrt(wB * pageW);
        // at t=2.3 it starts zooming back down toward wA smoothly (width strictly < f22 width)!
        expect(f21.state.camera.rect.width).toBeGreaterThan(poseB.state.camera.rect.width);
        const expectedMidRelW = Math.sqrt(poseB.state.camera.rect.width * pageW);
        expect(Math.abs(f22.state.camera.rect.width - expectedMidRelW)).toBeLessThan(1e-6);
        expect(f23.state.camera.rect.width).toBeLessThan(f22.state.camera.rect.width);
      }
      // Outgoing slide transition preserves fromState.camera even with empty overrides & emphasisBoxes!
      const tr = panTl.stateAt(31);
      expect(tr.type).toBe("transition");
      if (tr.type === "transition") {
        expect(tr.transition.fromState?.overrides).toBeUndefined();
        expect(tr.transition.fromState?.emphasisBoxes).toBeUndefined();
        expect(tr.transition.fromState?.camera).toEqual(poseA.state.camera);
      }
    }

    // 4. Timing warnings: ACTION_EXCEEDS_BEAT (vs beat end / transitionStartSec) & ATTENTION_BEFORE_ENTRANCE.
    const warnAudit = auditVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "none" },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "fade", durationSec: 0.3 },
            beats: [
              {
                durationSec: 0.4,
                pauseAfter: 0,
                actions: [{ effect: "zoom", target: target.node("card-a"), durationSec: 0.6 }],
              },
              {
                durationSec: 0.6,
                pauseAfter: 0.3,
                actions: [
                  { effect: "reveal", target: target.node("card-a"), durationSec: 0.3 },
                  {
                    effect: "zoom",
                    target: target.node("card-b"),
                    delaySec: 0.3,
                    durationSec: 0.5,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
          scene({
            pageId: "p2",
            beats: [{ durationSec: 0.5, pauseAfter: 0 }],
          }),
        ],
      }),
      targets: makeTargets(),
      video: fps10,
    });
    expect(warnAudit.hasErrors).toBe(false);
    expect(warnAudit.diagnostics.filter((d) => d.code === "ACTION_EXCEEDS_BEAT")).toHaveLength(2);
    expect(
      warnAudit.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE"),
    ).toHaveLength(1);
  });
});
