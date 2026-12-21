import { describe, expect, it } from "vitest";

import type {
  ChartTarget,
  ChartTargets,
  DocumentTargets,
  NodeTargetInfo,
} from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { easeInOutCubic, easeOutCubic, lateFade, lerp } from "../../src/video/easing.js";
import { chartTargetKey, frameTargetKey } from "../../src/video/resolver.js";
import type { ChartPart, ChartRole, FrameState } from "../../src/video/runtime.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import type { ActionSpec, StoryboardSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline.js";

const RECT = { x: 0, y: 0, width: 200, height: 100 };

function overrideOpacity(state: FrameState, key: string): number {
  const found = (state.overrides ?? []).find((o) => frameTargetKey(o.target) === key);
  return found?.opacity ?? 1;
}

function assertMonotonic(
  values: readonly number[],
  startExpected: number,
  endExpected: number,
  label: string,
): void {
  expect(values.length).toBeGreaterThan(2);
  const lo = Math.min(startExpected, endExpected);
  const hi = Math.max(startExpected, endExpected);
  const rising = endExpected >= startExpected;
  for (let i = 0; i < values.length; i += 1) {
    const v = values[i];
    expect(v, `${label}[${i}] within [${lo}, ${hi}]`).toBeGreaterThanOrEqual(lo - 1e-6);
    expect(v, `${label}[${i}] within [${lo}, ${hi}]`).toBeLessThanOrEqual(hi + 1e-6);
    if (i > 0) {
      const prev = values[i - 1];
      if (prev !== undefined && v !== undefined) {
        if (rising) {
          expect(v, `${label}[${i}] monotonic rising`).toBeGreaterThanOrEqual(prev - 1e-6);
        } else {
          expect(v, `${label}[${i}] monotonic falling`).toBeLessThanOrEqual(prev + 1e-6);
        }
      }
    }
  }
}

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
        headerRows: [
          {
            index: 0,
            firstCellText: "Metric",
            rect: { x: 0, y: 0, width: 100, height: 12 },
            cells: [{ colStart: 0, colSpan: 1, rect: { x: 0, y: 0, width: 100, height: 12 } }],
          },
        ],
        bodyRows: [
          {
            index: 0,
            kind: "data",
            firstCellText: "Revenue",
            rect: { x: 0, y: 12, width: 100, height: 12 },
            cells: [{ colStart: 0, colSpan: 1, rect: { x: 0, y: 12, width: 100, height: 12 } }],
          },
          {
            index: 1,
            kind: "data",
            firstCellText: "COGS",
            rect: { x: 0, y: 24, width: 100, height: 12 },
            cells: [{ colStart: 0, colSpan: 1, rect: { x: 0, y: 24, width: 100, height: 12 } }],
          },
          {
            index: 2,
            kind: "total",
            firstCellText: "EBITDA",
            rect: { x: 0, y: 36, width: 100, height: 14 },
            cells: [{ colStart: 0, colSpan: 1, rect: { x: 0, y: 36, width: 100, height: 14 } }],
          },
        ],
        columns: [{ index: 0, headerText: "Metric", rect: { x: 0, y: 0, width: 100, height: 50 } }],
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
          { index: 0, depth: 0, text: "Item 1", rect: { x: 0, y: 0, width: 100, height: 15 } },
          { index: 1, depth: 1, text: "Sub 1a", rect: { x: 10, y: 15, width: 90, height: 15 } },
          { index: 2, depth: 0, text: "Item 2", rect: { x: 0, y: 30, width: 100, height: 15 } },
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
        anchors: [
          { name: "a", rect: { x: 0, y: 0, width: 30, height: 20 } },
          { name: "b", rect: { x: 40, y: 0, width: 30, height: 20 } },
          { name: "hub", rect: { x: 0, y: 25, width: 30, height: 20 } },
          { name: "c1", rect: { x: 40, y: 25, width: 25, height: 20 } },
          { name: "c2", rect: { x: 70, y: 25, width: 25, height: 20 } },
        ],
        connectors: [
          {
            kind: "edge",
            index: 0,
            fromAnchor: "a",
            toAnchor: "b",
            labels: [
              { index: 0, elementId: "lbl-edge", rect: { x: 30, y: 5, width: 10, height: 10 } },
            ],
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
  ];

  return {
    pages: [
      { page: 1, pageId: "p1", size: { width: 960, height: 540 }, nodes: page1Nodes, spans: [] },
      { page: 2, pageId: "p2", size: { width: 960, height: 540 }, nodes: page2Nodes, spans: [] },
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
          spans: [],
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

      expect(tl.scenes).toHaveLength(2);
      const sc0 = tl.scenes[0];
      const sc1 = tl.scenes[1];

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

  it("lowers page-level highlight(target.node | rect) to FrameState.spotlight with zero-flash cross-fade, cutout coalescing, zoom/sub-target composition, and resting identity (Scenario 6)", () => {
    const video = { widthPx: 1280, heightPx: 720, fps: 10 };

    // 1. Node spotlight, rect spotlight, multi-cutout same beat, zero-flash A -> B cross-fade,
    //    coalesced repeated cutout across beats, and clean release to resting `{}`.
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [
            {
              id: "b0-node",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("hero"),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b1-crossfade-multi",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("badge"),
                  dimOpacity: 0.35,
                  padding: 8,
                  radius: 10,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  rect: { x: 400, y: 200, width: 180, height: 90 },
                  dimOpacity: 0.35,
                  padding: 0,
                  radius: 2,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b2-coalesce-same-cutout",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("badge"),
                  dimOpacity: 0.35,
                  padding: 8,
                  radius: 10,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b3-release-rest",
              durationSec: 1.0,
              pauseAfter: 0.2,
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "p2-b0", durationSec: 0.4, pauseAfter: 0 }],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets, video });

    // Beat 0 held (t=0.6s, frame 6): single node cutout with default padding=4, radius=4, weight=1, dimOpacity=0.25, opacity=1
    const fHold0 = tl.stateAt(6);
    expect(fHold0.type).toBe("frame");
    if (fHold0.type === "frame") {
      expect(fHold0.state.overrides).toBeUndefined();
      expect(fHold0.state.spotlight).toEqual({
        cutouts: [
          {
            region: { type: "target", target: { type: "node", id: "hero" } },
            padding: 4,
            radius: 4,
            weight: 1,
          },
        ],
        dimOpacity: 0.25,
        opacity: 1,
      });
    }

    // Mid A -> B cross-fade (t=1.2s, frame 12): ambient opacity stays EXACT 1.0 (zero background flash!),
    // hero tapers down while badge + rect ramp up, and dimOpacity smoothly blends between 0.25 and 0.35!
    const fCross = tl.stateAt(12);
    expect(fCross.type).toBe("frame");
    if (fCross.type === "frame") {
      const sp = fCross.state.spotlight;
      expect(sp).toBeDefined();
      if (sp !== undefined) {
        expect(sp.opacity).toBeCloseTo(1, 12);
        expect(sp.dimOpacity).toBeGreaterThan(0.25);
        expect(sp.dimOpacity).toBeLessThan(0.35);
        expect(sp.cutouts).toHaveLength(3);
        const heroCut = sp.cutouts.find(
          (c) =>
            c.region.type === "target" &&
            c.region.target.type === "node" &&
            c.region.target.id === "hero",
        );
        const badgeCut = sp.cutouts.find(
          (c) =>
            c.region.type === "target" &&
            c.region.target.type === "node" &&
            c.region.target.id === "badge",
        );
        const rectCut = sp.cutouts.find((c) => c.region.type === "rect");
        expect(heroCut?.weight).toBeGreaterThan(0);
        expect(heroCut?.weight).toBeLessThan(1);
        expect(badgeCut?.weight).toBeGreaterThan(0);
        expect(badgeCut?.weight).toBeLessThan(1);
        expect(badgeCut?.padding).toBe(8);
        expect(badgeCut?.radius).toBe(10);
        expect(rectCut?.weight).toBeGreaterThan(0);
        expect(rectCut?.padding).toBe(0);
        expect(rectCut?.radius).toBe(2);
      }
    }

    // Beat 1 held (t=1.6s, frame 16): multi-cutout spotlight with badge + explicit rect both at weight 1
    const fHold1 = tl.stateAt(16);
    expect(fHold1.type).toBe("frame");
    if (fHold1.type === "frame") {
      expect(fHold1.state.spotlight).toEqual({
        cutouts: [
          {
            region: { type: "target", target: { type: "node", id: "badge" } },
            padding: 8,
            radius: 10,
            weight: 1,
          },
          {
            region: { type: "rect", x: 400, y: 200, width: 180, height: 90 },
            padding: 0,
            radius: 2,
            weight: 1,
          },
        ],
        dimOpacity: 0.35,
        opacity: 1,
      });
    }

    // Mid B1 -> B2 cross-fade (t=2.2s, frame 22): shared `badge` cutout coalesced into ONE entry at weight 1.0!
    const fCoalesce = tl.stateAt(22);
    expect(fCoalesce.type).toBe("frame");
    if (fCoalesce.type === "frame") {
      const sp = fCoalesce.state.spotlight;
      expect(sp?.opacity).toBeCloseTo(1, 12);
      const badgeCuts = (sp?.cutouts ?? []).filter(
        (c) =>
          c.region.type === "target" &&
          c.region.target.type === "node" &&
          c.region.target.id === "badge",
      );
      expect(badgeCuts).toHaveLength(1);
      expect(badgeCuts[0]?.weight).toBeCloseTo(1, 12);
    }

    // Beat 3 mid-release (t=3.2s, frame 32): opacity between 0 and 1; post-release (t=3.6s, frame 36): exact `{}`!
    const fRelMid = tl.stateAt(32);
    const fRest = tl.stateAt(36);
    expect(fRelMid.type).toBe("frame");
    expect(fRest.type).toBe("frame");
    if (fRelMid.type === "frame" && fRest.type === "frame") {
      expect(fRelMid.state.spotlight?.opacity).toBeGreaterThan(0);
      expect(fRelMid.state.spotlight?.opacity).toBeLessThan(1);
      expect(fRest.state).toEqual({});
    }

    // 2. Composition: page-level highlight + sub-target chart highlight + zoom + emphasisBox + sceneEnd transition handoff
    const composeSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [
            {
              id: "comp",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("vbars"),
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  target: target.bar("vbars", "Q1"),
                  dimOpacity: 0.2,
                  until: "sceneEnd",
                },
                {
                  effect: "zoom",
                  target: target.node("vbars"),
                  durationSec: 0.4,
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  target: target.node("vbars"),
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "end", durationSec: 0.4, pauseAfter: 0 }],
        }),
      ],
    });
    const compTl = solveVideoTimeline({ storyboard: composeSb, targets, video });
    const fComp = compTl.stateAt(6);
    const fCompTr = compTl.stateAt(10);
    expect(fComp.type).toBe("frame");
    expect(fCompTr.type).toBe("transition");
    if (fComp.type === "frame" && fCompTr.type === "transition") {
      expect(fComp.state.spotlight?.cutouts).toHaveLength(1);
      expect(fComp.state.camera).toBeDefined();
      expect(fComp.state.emphasisBoxes).toHaveLength(1);
      // Sub-target chart highlight still dims chart data role and spotlights Q1 independently!
      const dataRoleOv = (fComp.state.overrides ?? []).find(
        (o) => o.target.type === "chartRole" && o.target.id === "vbars" && o.target.role === "data",
      );
      expect(dataRoleOv?.opacity).toBeCloseTo(0.2, 12);
      expect(
        (fComp.state.overrides ?? []).some(
          (o) =>
            o.target.type === "chart" &&
            o.target.id === "vbars" &&
            o.target.target.kind === "bar" &&
            o.target.target.categoryIndex === 0 &&
            o.opacity === 1,
        ),
      ).toBe(true);
      // Outgoing transition preserves spotlight on fromState!
      expect(fCompTr.transition.fromState?.spotlight).toEqual(fComp.state.spotlight);
    }

    // 3. ATTENTION_BEFORE_ENTRANCE fires for highlight(target.node) before reveal, not for highlight({ rect })
    const warnSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "early-spot",
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                { effect: "highlight", target: target.node("hero") },
                { effect: "highlight", rect: { x: 10, y: 10, width: 100, height: 50 } },
              ],
            },
            {
              id: "late-reveal",
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.3 }],
            },
          ],
        }),
      ],
    });
    const warnAudit = auditVideoTimeline({ storyboard: warnSb, targets, video });
    expect(warnAudit.hasErrors).toBe(false);
    const abe = warnAudit.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE");
    expect(abe).toHaveLength(1);
    expect(abe[0]?.target).toBe("hero");
  });

  it("eliminates cross-pool entry/exit brightening bumps and dark dips across all 5 sub-target pools (chart, table row/col, list, diagram)", () => {
    // Spatially realistic page with disjoint exhibit wrappers containing sub-targetable leaves.
    const crossTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 612, height: 792 },
          nodes: [
            {
              id: "ex-hero",
              kind: "box",
              astPath: "ex-hero",
              rect: { x: 32, y: 24, width: 548, height: 80 },
            },
            {
              id: "ex-chart",
              kind: "box",
              astPath: "ex-chart",
              rect: { x: 32, y: 120, width: 260, height: 150 },
            },
            {
              id: "ch-rev",
              kind: "chart",
              astPath: "ch-rev",
              rect: { x: 40, y: 140, width: 244, height: 120 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["FY24", "FY25", "FY26E"],
                series: [],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Target" }],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    label: "FY24",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "FY25",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "bar", categoryIndex: 2 },
                    label: "FY26E",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "mark", markIndex: 0 },
                    label: "Target",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "ex-table",
              kind: "box",
              astPath: "ex-table",
              rect: { x: 312, y: 120, width: 268, height: 150 },
            },
            {
              id: "tbl-pnl",
              kind: "table",
              astPath: "tbl-pnl",
              rect: { x: 320, y: 140, width: 252, height: 120 },
              detail: {
                type: "table",
                headerRows: [
                  {
                    index: 0,
                    firstCellText: "Metric",
                    rect: { x: 320, y: 140, width: 252, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 320, y: 140, width: 100, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 420, y: 140, width: 76, height: 30 } },
                      { colStart: 2, colSpan: 1, rect: { x: 496, y: 140, width: 76, height: 30 } },
                    ],
                  },
                ],
                bodyRows: [
                  {
                    index: 0,
                    kind: "data",
                    firstCellText: "Revenue",
                    rect: { x: 320, y: 170, width: 252, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 320, y: 170, width: 100, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 420, y: 170, width: 76, height: 30 } },
                      { colStart: 2, colSpan: 1, rect: { x: 496, y: 170, width: 76, height: 30 } },
                    ],
                  },
                  {
                    index: 1,
                    kind: "subtotal",
                    firstCellText: "Adj. EBITDA",
                    rect: { x: 320, y: 200, width: 252, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 320, y: 200, width: 100, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 420, y: 200, width: 76, height: 30 } },
                      { colStart: 2, colSpan: 1, rect: { x: 496, y: 200, width: 76, height: 30 } },
                    ],
                  },
                  {
                    index: 2,
                    kind: "total",
                    firstCellText: "Free Cash Flow",
                    rect: { x: 320, y: 230, width: 252, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 320, y: 230, width: 100, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 420, y: 230, width: 76, height: 30 } },
                      { colStart: 2, colSpan: 1, rect: { x: 496, y: 230, width: 76, height: 30 } },
                    ],
                  },
                ],
                columns: [
                  {
                    index: 0,
                    headerText: "Metric",
                    rect: { x: 320, y: 140, width: 100, height: 120 },
                  },
                  {
                    index: 1,
                    headerText: "FY25",
                    rect: { x: 420, y: 140, width: 76, height: 120 },
                  },
                  {
                    index: 2,
                    headerText: "FY26E",
                    rect: { x: 496, y: 140, width: 76, height: 120 },
                  },
                ],
              },
            },
            {
              id: "lst-risks",
              kind: "list",
              astPath: "lst-risks",
              rect: { x: 40, y: 310, width: 244, height: 120 },
              detail: {
                type: "list",
                items: [
                  {
                    index: 0,
                    depth: 0,
                    text: "Grid queues",
                    rect: { x: 40, y: 310, width: 244, height: 40 },
                  },
                  {
                    index: 1,
                    depth: 0,
                    text: "Cell supply",
                    rect: { x: 40, y: 350, width: 244, height: 40 },
                  },
                  {
                    index: 2,
                    depth: 0,
                    text: "FX",
                    rect: { x: 40, y: 390, width: 244, height: 40 },
                  },
                ],
              },
            },
            {
              id: "ex-diag",
              kind: "box",
              astPath: "ex-diag",
              rect: { x: 312, y: 300, width: 268, height: 150 },
            },
            {
              id: "lbl-d0",
              kind: "text",
              astPath: "lbl-d0",
              rect: { x: 340, y: 340, width: 40, height: 12 },
            },
            {
              id: "lbl-d1",
              kind: "text",
              astPath: "lbl-d1",
              rect: { x: 420, y: 340, width: 40, height: 12 },
            },
            {
              id: "diag-arch",
              kind: "diagram",
              astPath: "diag-arch",
              rect: { x: 320, y: 316, width: 252, height: 124 },
              detail: {
                type: "diagram",
                anchors: [
                  { name: "a", rect: { x: 320, y: 316, width: 50, height: 40 } },
                  { name: "b", rect: { x: 390, y: 316, width: 50, height: 40 } },
                  { name: "c", rect: { x: 460, y: 316, width: 50, height: 40 } },
                  { name: "d", rect: { x: 520, y: 316, width: 50, height: 40 } },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "a",
                    toAnchor: "b",
                    labels: [
                      {
                        index: 0,
                        elementId: "lbl-d0",
                        rect: { x: 340, y: 340, width: 40, height: 12 },
                      },
                    ],
                  },
                  {
                    kind: "bus",
                    index: 1,
                    fromAnchor: "b",
                    labels: [],
                    branches: [
                      {
                        index: 0,
                        toAnchor: "c",
                        labels: [
                          {
                            index: 0,
                            elementId: "lbl-d1",
                            rect: { x: 420, y: 340, width: 40, height: 12 },
                          },
                        ],
                      },
                      { index: 1, toAnchor: "d", labels: [] },
                    ],
                  },
                ],
              },
            },
            {
              id: "ex-outro",
              kind: "box",
              astPath: "ex-outro",
              rect: { x: 32, y: 500, width: 548, height: 100 },
            },
            {
              id: "ch-outside",
              kind: "chart",
              astPath: "ch-outside",
              rect: { x: 32, y: 620, width: 200, height: 100 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["A", "B"],
                series: [],
                marks: [],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    label: "A",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "B",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    const nodeById = new Map<string, NodeTargetInfo>();
    for (const n of crossTargets.pages[0]?.nodes ?? []) {
      nodeById.set(n.id, n);
    }

    const pageVisibilityFor = (state: FrameState, nodeId: string): number => {
      const sp = state.spotlight;
      if (sp === undefined) {
        return 1;
      }
      const nRect = nodeById.get(nodeId)?.rect;
      if (nRect === undefined) {
        return 1;
      }
      let cutW = 0;
      for (const c of sp.cutouts) {
        const pad = c.padding ?? 0;
        const r =
          c.region.type === "rect"
            ? c.region
            : c.region.target.type === "node"
              ? nodeById.get(c.region.target.id)?.rect
              : undefined;
        if (r === undefined) {
          continue;
        }
        const covers =
          r.x - pad <= nRect.x + 1e-3 &&
          r.y - pad <= nRect.y + 1e-3 &&
          r.x + r.width + pad >= nRect.x + nRect.width - 1e-3 &&
          r.y + r.height + pad >= nRect.y + nRect.height - 1e-3;
        if (covers) {
          cutW = Math.min(1, cutW + (c.weight ?? 1));
        }
      }
      return 1 - (1 - cutW) * (sp.opacity ?? 1) * (1 - sp.dimOpacity);
    };

    // Use 30fps and releaseDurationSec=0.4s (> DEFAULT_ATTENTION_RAMP_IN_SEC=0.2s) to expose both
    // the multiplicative 0.40 bump and any uncoupled 0.2s vs 0.4s ramp-in mismatch!
    const video = { widthPx: 1080, heightPx: 1398, fps: 30 };
    const sb = storyboard({
      defaults: { dimOpacity: 0.24, releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            // Beat 0 [0.0..1.0s]: Hero page spotlight only
            {
              id: "b0-hero",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "highlight", target: target.node("ex-hero"), until: "nextBeat" }],
            },
            // Beat 1 [1.0..2.0s]: Chart data + mark inside ex-chart (d_sub=0.30 > d_page=0.24)
            {
              id: "b1-chart",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-chart"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.bar("ch-rev", "FY26E"),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 2 [2.0..3.0s]: Table body row inside ex-table (d_sub=0.30 > d_page=0.24)
            {
              id: "b2-table-row",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-table"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl-pnl", "Adj. EBITDA"),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 3 [3.0..4.0s]: Explicit rect covering list (d_sub=0.32 > d_page=0.24)
            {
              id: "b3-list",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  rect: { x: 32, y: 300, width: 260, height: 140 },
                  padding: 4,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.listItem("lst-risks", 0),
                  dimOpacity: 0.32,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 4 [4.0..5.0s]: Diagram bus branch inside ex-diag (d_sub=0.28 > d_page=0.24)
            {
              id: "b4-diag",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-diag"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.diagramBusBranch("diag-arch", { fromAnchor: "b" }, "c"),
                  dimOpacity: 0.28,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 5 [5.0..6.0s]: Table column inside ex-table with d_sub=0.18 < d_page=0.24
            {
              id: "b5-table-col",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-table"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.tableColumn("tbl-pnl", "FY26E"),
                  dimOpacity: 0.18,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 6 [6.0..7.0s]: Outro spotlight only (clean exit of Beat 5)
            {
              id: "b6-outro",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                { effect: "highlight", target: target.node("ex-outro"), until: "sceneEnd" },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets: crossTargets, video });

    const sampleRange = (
      startF: number,
      endF: number,
      fn: (state: FrameState) => number,
    ): number[] => {
      const out: number[] = [];
      for (let f = startF; f <= endF; f += 1) {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          out.push(fn(u.state));
        }
      }
      return out;
    };

    const chartDataKey = frameTargetKey({ type: "chartRole", id: "ch-rev", role: "data" });
    const chartFocusKey = frameTargetKey({
      type: "chart",
      id: "ch-rev",
      target: { kind: "bar", categoryIndex: 2 },
    });
    const tblPeerRowKey = frameTargetKey({ type: "tableBodyRow", id: "tbl-pnl", index: 0 });
    const tblFocusRowKey = frameTargetKey({ type: "tableBodyRow", id: "tbl-pnl", index: 1 });
    const listPeerKey = frameTargetKey({ type: "listItem", id: "lst-risks", index: 1 });
    const diagPeerEdgeKey = frameTargetKey({ type: "diagramConnector", id: "diag-arch", index: 0 });
    const diagPeerLabelKey = frameTargetKey({ type: "node", id: "lbl-d0" });
    const diagPeerBranchKey = frameTargetKey({
      type: "diagramBusBranch",
      id: "diag-arch",
      connectorIndex: 1,
      branchIndex: 1,
    });
    const tblPeerColKey = frameTargetKey({ type: "tableColumn", id: "tbl-pnl", index: 0 });

    // Beat 0 -> Beat 1 [frames 30..42]: ch-rev peers rise monotonically 0.24 -> 0.30 (zero 0.40 bump, zero dip!),
    // focused FY26E bar rises monotonically 0.24 -> 1.00.
    assertMonotonic(
      sampleRange(
        30,
        42,
        (st) => pageVisibilityFor(st, "ch-rev") * overrideOpacity(st, chartDataKey),
      ),
      0.24,
      0.3,
      "chart entry peer",
    );
    assertMonotonic(
      sampleRange(
        30,
        42,
        (st) => pageVisibilityFor(st, "ch-rev") * overrideOpacity(st, chartFocusKey),
      ),
      0.24,
      1.0,
      "chart entry focus",
    );

    // Beat 1 -> Beat 2 [frames 60..72]: ch-rev peers fall monotonically 0.30 -> 0.24 (zero 0.40 exit bump!),
    // tbl-pnl peer rows rise monotonically 0.24 -> 0.30, focused row rises 0.24 -> 1.00.
    assertMonotonic(
      sampleRange(
        60,
        72,
        (st) => pageVisibilityFor(st, "ch-rev") * overrideOpacity(st, chartDataKey),
      ),
      0.3,
      0.24,
      "chart exit peer",
    );
    assertMonotonic(
      sampleRange(
        60,
        72,
        (st) => pageVisibilityFor(st, "tbl-pnl") * overrideOpacity(st, tblPeerRowKey),
      ),
      0.24,
      0.3,
      "table row entry peer",
    );
    assertMonotonic(
      sampleRange(
        60,
        72,
        (st) => pageVisibilityFor(st, "tbl-pnl") * overrideOpacity(st, tblFocusRowKey),
      ),
      0.24,
      1.0,
      "table row entry focus",
    );

    // Beat 2 -> Beat 3 [frames 90..102]: tbl-pnl peer rows fall 0.30 -> 0.24; lst-risks (explicit rect cutout) rises 0.24 -> 0.32.
    assertMonotonic(
      sampleRange(
        90,
        102,
        (st) => pageVisibilityFor(st, "tbl-pnl") * overrideOpacity(st, tblPeerRowKey),
      ),
      0.3,
      0.24,
      "table row exit peer",
    );
    assertMonotonic(
      sampleRange(
        90,
        102,
        (st) => pageVisibilityFor(st, "lst-risks") * overrideOpacity(st, listPeerKey),
      ),
      0.24,
      0.32,
      "list entry peer (rect cutout)",
    );

    // Beat 3 -> Beat 4 [frames 120..132]: lst-risks falls 0.32 -> 0.24; diag-arch peer edge, label, and inactive branch rise 0.24 -> 0.28.
    assertMonotonic(
      sampleRange(
        120,
        132,
        (st) => pageVisibilityFor(st, "lst-risks") * overrideOpacity(st, listPeerKey),
      ),
      0.32,
      0.24,
      "list exit peer",
    );
    assertMonotonic(
      sampleRange(
        120,
        132,
        (st) => pageVisibilityFor(st, "diag-arch") * overrideOpacity(st, diagPeerEdgeKey),
      ),
      0.24,
      0.28,
      "diagram edge entry peer",
    );
    assertMonotonic(
      sampleRange(
        120,
        132,
        (st) => pageVisibilityFor(st, "diag-arch") * overrideOpacity(st, diagPeerLabelKey),
      ),
      0.24,
      0.28,
      "diagram label entry peer",
    );
    assertMonotonic(
      sampleRange(
        120,
        132,
        (st) => pageVisibilityFor(st, "diag-arch") * overrideOpacity(st, diagPeerBranchKey),
      ),
      0.24,
      0.28,
      "diagram bus branch entry peer",
    );

    // Beat 4 -> Beat 5 [frames 150..162]: diag-arch falls 0.28 -> 0.24; tbl-pnl column (d_sub=0.18 < d_page=0.24) falls 0.24 -> 0.18.
    assertMonotonic(
      sampleRange(
        150,
        162,
        (st) => pageVisibilityFor(st, "diag-arch") * overrideOpacity(st, diagPeerEdgeKey),
      ),
      0.28,
      0.24,
      "diagram edge exit peer",
    );
    assertMonotonic(
      sampleRange(
        150,
        162,
        (st) => pageVisibilityFor(st, "tbl-pnl") * overrideOpacity(st, tblPeerColKey),
      ),
      0.24,
      0.18,
      "table col entry peer (d_sub < d_page)",
    );

    // Beat 5 -> Beat 6 [frames 180..192]: tbl-pnl column rises monotonically 0.18 -> 0.24.
    assertMonotonic(
      sampleRange(
        180,
        192,
        (st) => pageVisibilityFor(st, "tbl-pnl") * overrideOpacity(st, tblPeerColKey),
      ),
      0.18,
      0.24,
      "table col exit peer (d_sub < d_page)",
    );

    // Edge invariants:
    // (a) Uncovered sub-target outside any active page cutout stays uncoupled;
    // (b) Sub-target with until:"sceneEnd" while enclosing page spotlight closes declines smoothly 0.30 -> 0.072 without snapping.
    const edgeSb = storyboard({
      defaults: { dimOpacity: 0.24, releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "e0",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-chart"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.bar("ch-rev", "FY26E"),
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  target: target.bar("ch-outside", "A"),
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
              ],
            },
            {
              id: "e1",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                { effect: "highlight", target: target.node("ex-outro"), until: "sceneEnd" },
              ],
            },
          ],
        }),
      ],
    });
    const edgeTl = solveVideoTimeline({ storyboard: edgeSb, targets: crossTargets, video });
    const outsideKey = frameTargetKey({ type: "chartRole", id: "ch-outside", role: "data" });
    const fMid = edgeTl.stateAt(36); // t = 1.2s, midpoint of Beat 0 -> Beat 1 page cross-fade
    expect(fMid.type).toBe("frame");
    if (fMid.type === "frame") {
      // Uncovered chart keeps exact raw dimOpacity 0.30
      expect(overrideOpacity(fMid.state, outsideKey)).toBeCloseTo(0.3, 12);
    }
    // sceneEnd sub-target inside closing cutout declines monotonically from 0.30 -> 0.24 * 0.30 = 0.072
    const sceneEndCurve: number[] = [];
    for (let f = 30; f <= 42; f += 1) {
      const u = edgeTl.stateAt(f);
      if (u.type === "frame") {
        sceneEndCurve.push(
          pageVisibilityFor(u.state, "ch-rev") * overrideOpacity(u.state, chartDataKey),
        );
      }
    }
    assertMonotonic(sceneEndCurve, 0.3, 0.24 * 0.3, "sceneEnd sub-target under closing cutout");

    // (c) Chart mark & table header row spotlights compensate symmetrically, and shared-cutout
    //     continuation (same enclosing cutout across consecutive beats) keeps cutoutWeight=1 (pure same-pool cross-fade).
    const markAndSharedSb = storyboard({
      defaults: { dimOpacity: 0.24, releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "m0",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "highlight", target: target.node("ex-hero"), until: "nextBeat" }],
            },
            {
              id: "m1",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-chart"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.mark("ch-rev", { label: "Target" }),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "m2",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-chart"),
                  padding: 6,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.bar("ch-rev", "FY25"),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "m3",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("ex-table"),
                  padding: 6,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  target: target.tableHeaderRow("tbl-pnl", 0),
                  dimOpacity: 0.32,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const markAndSharedTl = solveVideoTimeline({
      storyboard: markAndSharedSb,
      targets: crossTargets,
      video,
    });
    const chartMarkKey = frameTargetKey({ type: "chartRole", id: "ch-rev", role: "mark" });
    const markEntryCurve: number[] = [];
    for (let f = 30; f <= 42; f += 1) {
      const u = markAndSharedTl.stateAt(f);
      if (u.type === "frame") {
        // Under a mark highlight, data role dims monotonically 0.24 -> 0.30 while mark role also stays bounded
        markEntryCurve.push(
          pageVisibilityFor(u.state, "ch-rev") * overrideOpacity(u.state, chartDataKey),
        );
        const markEff =
          pageVisibilityFor(u.state, "ch-rev") * overrideOpacity(u.state, chartMarkKey);
        expect(markEff).toBeGreaterThanOrEqual(0.24 - 1e-6);
        expect(markEff).toBeLessThanOrEqual(0.3 + 1e-6);
      }
    }
    assertMonotonic(markEntryCurve, 0.24, 0.3, "chart mark entry data peer");

    // Shared-cutout Beat 1 -> Beat 2 [frames 60..72]: ex-chart cutout stays at 1.0, so ch-rev data role stays rock-steady at 0.30!
    for (let f = 60; f <= 72; f += 1) {
      const u = markAndSharedTl.stateAt(f);
      if (u.type === "frame") {
        expect(pageVisibilityFor(u.state, "ch-rev")).toBeCloseTo(1, 12);
        expect(overrideOpacity(u.state, chartDataKey)).toBeCloseTo(0.3, 12);
      }
    }

    // Table header row entry [frames 90..102]: body peers rise monotonically 0.24 -> 0.32
    const hdrEntryBodyCurve: number[] = [];
    for (let f = 90; f <= 102; f += 1) {
      const u = markAndSharedTl.stateAt(f);
      if (u.type === "frame") {
        hdrEntryBodyCurve.push(
          pageVisibilityFor(u.state, "tbl-pnl") * overrideOpacity(u.state, tblPeerRowKey),
        );
      }
    }
    assertMonotonic(hdrEntryBodyCurve, 0.24, 0.32, "table header row entry body peer");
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
      // Negative highlight padding on raw spec
      {
        scenes: [
          {
            pageId: "p1",
            beats: [
              {
                pauseAfter: 1,
                actions: [
                  {
                    effect: "highlight",
                    target: target.node("hero"),
                    padding: -1,
                  },
                ],
              },
            ],
          },
        ],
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
    }

    // Unknown own key on raw spec (including removed `captions`, via Reflect.apply without type casts)
    for (const rawWithUnknownKey of [
      { scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }], unknownProp: true },
      {
        captions: { mode: "sidecar" },
        scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }],
      },
    ]) {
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
    }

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
        spans: [],
      },
    ],
  };
}

describe("polymorphic revealChart kinematics across all 17 presets, Sankey skip-stage timing, and auto-late-fade marks (Scenarios 5–6)", () => {
  const allTargets = makeAllPresetsTargets();
  const fps20 = { widthPx: 1280, heightPx: 720, fps: 20 };

  it("emits exact per-preset kinematics for stackedArea, lines, footballField, scatter, bubble, pie, donut, treemap, and groupedTreemap and settles to {}", () => {
    const sb = storyboard({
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

  it("computes full-page camera framing, piecewise continuous A->B pans, interrupted releases, FrameRun dedup, warnings, and zoomed transitions", () => {
    const pageW = 960;
    const pageH = 540;
    const aspect = pageW / pageH;
    const fps10 = { widthPx: 960, heightPx: 540, fps: 10 };

    const makeTargets = (): DocumentTargets => ({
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
          ],
          spans: [],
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
          spans: [],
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

    // 1. Full-page zoom framing (no pinnedNodes); zooming to full-page smoothly returns to resting `{}`.
    const fullPageTl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                caption: "Zoom to card-a",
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
    const fullPageZoomed = fullPageTl.stateAt(8);
    const fullPageZoomedOut = fullPageTl.stateAt(16); // after 0.4s zoom-out to full-bg
    expect(fullPageZoomed.type).toBe("frame");
    expect(fullPageZoomedOut.type).toBe("frame");
    if (fullPageZoomed.type === "frame" && fullPageZoomedOut.type === "frame") {
      const cam = fullPageZoomed.state.camera;
      expect(cam).toBeDefined();
      if (cam !== undefined) {
        assertValidCameraRect(cam.rect);
        const zoom = pageW / cam.rect.width;
        expect(zoom).toBeLessThanOrEqual(3.5 + 1e-9);
        const screenTop = (96 - cam.rect.y) * zoom;
        const screenBottom = (324 - cam.rect.y) * zoom;
        expect(screenTop).toBeGreaterThanOrEqual(-1e-6);
        expect(screenBottom).toBeLessThanOrEqual(pageH + 1e-6);
      }
      // Explicit zoom to full-page smoothly returns to resting `{}` with camera omitted!
      expect(fullPageZoomedOut.state).toEqual({});
    }
    // Mid-zoom-out frame at t=1.2s is strictly between card-a rect and full page!
    const fullPageMidOut = fullPageTl.stateAt(12);
    if (
      fullPageZoomed.type === "frame" &&
      fullPageMidOut.type === "frame" &&
      fullPageZoomed.state.camera !== undefined &&
      fullPageMidOut.state.camera !== undefined
    ) {
      expect(fullPageMidOut.state.camera.rect.width).toBeGreaterThan(
        fullPageZoomed.state.camera.rect.width,
      );
      expect(fullPageMidOut.state.camera.rect.width).toBeLessThan(pageW);
    }

    // 2. Single zoom (`until: "nextBeat"`): easeInOutCubic geometric scale, static-hold FrameRun dedup,
    //    smooth release over `defaults.releaseDurationSec`, and final-beat release before transitionStartSec.
    const singleZoomTl = solveVideoTimeline({
      storyboard: storyboard({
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

const overridesMap = (state: FrameState) =>
  new Map((state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));

function effectiveTblPnlCellOp(state: FrameState, rowIndex: number, colIndex: number): number {
  const m = overridesMap(state);
  const rOp =
    m.get(frameTargetKey({ type: "tableBodyRow", id: "tbl-pnl", index: rowIndex }))?.opacity ?? 1;
  const cOp =
    m.get(
      frameTargetKey({
        type: "tableCell",
        id: "tbl-pnl",
        section: "body",
        rowIndex,
        colIndex,
      }),
    )?.opacity ?? 1;
  return rOp * cOp;
}

function makeTrack2Targets(): DocumentTargets {
  return {
    pages: [
      {
        page: 1,
        pageId: "p1",
        size: { width: 960, height: 540 },
        nodes: [
          {
            id: "card-a",
            kind: "box",
            astPath: "card-a",
            rect: { x: 40, y: 40, width: 160, height: 80 },
          },
          {
            id: "card-b",
            kind: "box",
            astPath: "card-b",
            rect: { x: 240, y: 40, width: 160, height: 80 },
          },
          {
            id: "dual-stage5",
            kind: "box",
            astPath: "dual-stage5",
            rect: { x: 740, y: 300, width: 120, height: 60 },
          },
          {
            id: "tbl-pnl",
            kind: "table",
            astPath: "tbl-pnl",
            rect: { x: 40, y: 150, width: 400, height: 150 },
            detail: {
              type: "table",
              headerRows: [
                {
                  index: 0,
                  firstCellText: "Line Item",
                  rect: { x: 40, y: 150, width: 400, height: 30 },
                  cells: [
                    { colStart: 0, colSpan: 1, rect: { x: 40, y: 150, width: 160, height: 30 } },
                    { colStart: 1, colSpan: 1, rect: { x: 200, y: 150, width: 120, height: 30 } },
                    { colStart: 2, colSpan: 1, rect: { x: 320, y: 150, width: 120, height: 30 } },
                  ],
                },
              ],
              bodyRows: [
                {
                  index: 0,
                  kind: "section",
                  firstCellText: "INCOME STATEMENT",
                  rect: { x: 40, y: 180, width: 400, height: 30 },
                  cells: [
                    { colStart: 0, colSpan: 3, rect: { x: 40, y: 180, width: 400, height: 30 } },
                  ],
                },
                {
                  index: 1,
                  kind: "data",
                  firstCellText: "Adj. EBITDA",
                  rect: { x: 40, y: 210, width: 400, height: 30 },
                  cells: [
                    { colStart: 0, colSpan: 1, rect: { x: 40, y: 210, width: 160, height: 30 } },
                    { colStart: 1, colSpan: 1, rect: { x: 200, y: 210, width: 120, height: 30 } },
                    { colStart: 2, colSpan: 1, rect: { x: 320, y: 210, width: 120, height: 30 } },
                  ],
                },
                {
                  index: 2,
                  kind: "total",
                  firstCellText: "Free Cash Flow",
                  rect: { x: 40, y: 240, width: 400, height: 30 },
                  cells: [
                    { colStart: 0, colSpan: 1, rect: { x: 40, y: 240, width: 160, height: 30 } },
                    { colStart: 1, colSpan: 1, rect: { x: 200, y: 240, width: 120, height: 30 } },
                    { colStart: 2, colSpan: 1, rect: { x: 320, y: 240, width: 120, height: 30 } },
                  ],
                },
                {
                  index: 3,
                  kind: "data",
                  firstCellText: "Capex",
                  rect: { x: 40, y: 270, width: 400, height: 30 },
                  cells: [
                    { colStart: 0, colSpan: 1, rect: { x: 40, y: 270, width: 160, height: 30 } },
                    { colStart: 1, colSpan: 1, rect: { x: 200, y: 270, width: 120, height: 30 } },
                    { colStart: 2, colSpan: 1, rect: { x: 320, y: 270, width: 120, height: 30 } },
                  ],
                },
              ],
              columns: [
                {
                  index: 0,
                  headerText: "Line Item",
                  rect: { x: 40, y: 150, width: 160, height: 150 },
                },
                { index: 1, headerText: "FY25", rect: { x: 200, y: 150, width: 120, height: 150 } },
                {
                  index: 2,
                  headerText: "FY26E",
                  rect: { x: 320, y: 150, width: 120, height: 150 },
                },
              ],
            },
          },
          {
            id: "lst-risks",
            kind: "list",
            astPath: "lst-risks",
            rect: { x: 40, y: 330, width: 220, height: 90 },
            detail: {
              type: "list",
              items: [
                {
                  index: 0,
                  depth: 0,
                  text: "Grid queues",
                  rect: { x: 40, y: 330, width: 220, height: 30 },
                },
                {
                  index: 1,
                  depth: 0,
                  text: "Cell supply",
                  rect: { x: 40, y: 360, width: 220, height: 30 },
                },
                {
                  index: 2,
                  depth: 0,
                  text: "Policy risk",
                  rect: { x: 40, y: 390, width: 220, height: 30 },
                },
              ],
            },
          },
          {
            id: "arch",
            kind: "diagram",
            astPath: "arch",
            rect: { x: 480, y: 150, width: 420, height: 240 },
            detail: {
              type: "diagram",
              anchors: [
                { name: "parent", rect: { x: 490, y: 160, width: 180, height: 120 } },
                {
                  name: "childA",
                  rect: { x: 500, y: 180, width: 70, height: 80 },
                  parentAnchor: "parent",
                },
                {
                  name: "childB",
                  rect: { x: 585, y: 180, width: 70, height: 80 },
                  parentAnchor: "parent",
                },
                { name: "other", rect: { x: 700, y: 160, width: 180, height: 120 } },
                {
                  name: "otherChild",
                  rect: { x: 720, y: 180, width: 140, height: 80 },
                  parentAnchor: "other",
                },
                {
                  name: "stage5",
                  rect: { x: 740, y: 300, width: 120, height: 60 },
                  elementId: "dual-stage5",
                },
              ],
              connectors: [
                {
                  kind: "edge",
                  index: 0,
                  fromAnchor: "childA",
                  toAnchor: "otherChild",
                  labels: [],
                },
              ],
            },
          },
        ],
        spans: [],
      },
    ],
  };
}

function makeFinalBeatTransitionStoryboard(
  transition: { readonly type: "fade"; readonly durationSec: number } | { readonly type: "cut" },
) {
  return storyboard({
    defaults: { beatPauseSec: 0, sceneEndPauseSec: 0 },
    scenes: [
      scene({
        pageId: "p1",
        transition,
        beats: [
          {
            id: "b-final",
            durationSec: 1.0,
            pauseAfter: 0.6,
            actions: [
              {
                effect: "highlight",
                target: target.node("card-a"),
                at: 0.9,
                until: "sceneEnd",
              },
              {
                effect: "emphasisBox",
                target: target.node("card-b"),
                style: "underline",
                at: 0.7,
                durationSec: 0.5,
                until: "sceneEnd",
              },
            ],
          },
        ],
      }),
      scene({
        pageId: "p2",
        beats: [{ id: "b-next", durationSec: 1.0, pauseAfter: 0.4 }],
      }),
    ],
  });
}

describe("Track 2: Precision focus, intra-beat fractional handoffs, table cells, nested diagram anchors, active emphasisBox, and multi-target zoom", () => {
  const fps20 = { widthPx: 960, heightPx: 540, fps: 20 } as const;

  it("Scenario 1 & 2: cohort-keyed intra-beat fractional handoffs scale with beatDurations, stay zero-flash across midpoints, eliminate LONG_STATIC_HOLD, and reject speechDurationSec === 0", () => {
    const targets = makeTrack2Targets();
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              caption: "First grid queues, then cell supply.",
              actions: [
                {
                  effect: "highlight",
                  target: target.listItem("lst-risks", 0),
                  dimOpacity: 0.3,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "highlight",
                  target: target.listItem("lst-risks", 1),
                  dimOpacity: 0.3,
                  at: 0.5,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b1",
              durationSec: 1.0,
              pauseAfter: 0,
            },
          ],
        }),
      ],
    });

    // Solve the same storyboard at 4.0s vs 8.0s beat duration -> handoff shifts strictly to 0.5 * speechDurationSec
    for (const dur of [4.0, 8.0] as const) {
      const tl = solveVideoTimeline({
        storyboard: sb,
        targets,
        video: fps20,
        beatDurations: { b0: dur, b1: 1.0 },
      });
      const handoffFrame = Math.round(0.5 * dur * fps20.fps);
      const releaseEndFrame = Math.round((0.5 * dur + 0.4) * fps20.fps);

      let prevA = 1.0;
      let prevB = 0.3;
      let sawMidpoint = false;
      for (let f = handoffFrame; f <= releaseEndFrame; f += 1) {
        const unit = tl.stateAt(f);
        expect(unit.type).toBe("frame");
        if (unit.type !== "frame") {
          continue;
        }
        assertNoDuplicateOverrideTargets(unit.state);
        const ovs = overridesMap(unit.state);
        const opA =
          ovs.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 0 }))?.opacity ?? 1;
        const opB =
          ovs.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 1 }))?.opacity ?? 1;
        const opPeer =
          ovs.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 2 }))?.opacity ?? 1;

        // Peer stays strictly constant at 0.30 across every single midpoint frame (ZERO flash!)
        expect(opPeer).toBeCloseTo(0.3, 9);
        // A dims monotonically 1.0 -> 0.30, B brightens monotonically 0.30 -> 1.0
        expect(opA).toBeLessThanOrEqual(prevA + 1e-9);
        expect(opB).toBeGreaterThanOrEqual(prevB - 1e-9);
        if (opA < 0.95 && opA > 0.35) {
          sawMidpoint = true;
          expect(opA + opB).toBeCloseTo(1.3, 6);
        }
        prevA = opA;
        prevB = opB;
      }
      expect(sawMidpoint).toBe(true);
      expect(prevA).toBeCloseTo(0.3, 6);
      expect(prevB).toBeCloseTo(1.0, 6);
    }

    // Splitting a 9.0s beat with an intra-beat handoff avoids LONG_STATIC_HOLD (threshold 8.0s)
    const audit9s = auditVideoTimeline({
      storyboard: sb,
      targets,
      video: fps20,
      beatDurations: { b0: 9.0, b1: 1.0 },
    });
    expect(audit9s.hasErrors).toBe(false);
    expect(audit9s.diagnostics.some((d) => d.code === "LONG_STATIC_HOLD")).toBe(false);

    // Scenario 2: Disjoint A -> B -> A solves cleanly with zero flash
    const abaTl = solveVideoTimeline({
      storyboard: storyboard({
        defaults: { releaseDurationSec: 0.3, beatPauseSec: 0, sceneEndPauseSec: 0 },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "b-aba",
                durationSec: 6.0,
                actions: [
                  {
                    effect: "highlight",
                    target: target.listItem("lst-risks", 0),
                    dimOpacity: 0.3,
                    at: 0,
                    untilAt: 0.33,
                  },
                  {
                    effect: "highlight",
                    target: target.listItem("lst-risks", 1),
                    dimOpacity: 0.3,
                    at: 0.33,
                    untilAt: 0.66,
                  },
                  {
                    effect: "highlight",
                    target: target.listItem("lst-risks", 0),
                    dimOpacity: 0.3,
                    at: 0.66,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets,
      video: fps20,
    });
    const fReturnA = abaTl.stateAt(Math.round(5.0 * fps20.fps));
    expect(fReturnA.type).toBe("frame");
    if (fReturnA.type === "frame") {
      const m = overridesMap(fReturnA.state);
      expect(
        m.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 0 })),
      ).toBeUndefined();
      expect(
        m.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 1 }))?.opacity,
      ).toBeCloseTo(0.3, 6);
      expect(
        m.get(frameTargetKey({ type: "listItem", id: "lst-risks", index: 2 }))?.opacity,
      ).toBeCloseTo(0.3, 6);
    }

    // Scenario 2: Fractional timing on speechDurationSec === 0 beat emits INVALID_BEAT_TIMING
    const zeroSpeechAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "silent-0",
                pauseAfter: 2.0,
                actions: [
                  { effect: "highlight", target: target.listItem("lst-risks", 0), at: 0.5 },
                ],
              },
            ],
          }),
        ],
      }),
      targets,
      video: fps20,
    });
    expect(zeroSpeechAudit.hasErrors).toBe(true);
    expect(zeroSpeechAudit.diagnostics.some((d) => d.code === "INVALID_BEAT_TIMING")).toBe(true);
  });

  it("Scenario 3: unified table row+cell spotlight keeps headers crisp, emits O(R+C) overrides, handles colSpan, and eliminates dark dips on cross-row cell handoffs", () => {
    const targets = makeTrack2Targets();
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-cells",
              durationSec: 4.0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.tableCell("tbl-pnl", { row: "Adj. EBITDA", column: 0 }),
                    target.tableCell("tbl-pnl", { row: "Adj. EBITDA", column: "FY26E" }),
                  ],
                  dimOpacity: 0.3,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "highlight",
                  targets: [
                    target.tableCell("tbl-pnl", { row: "Free Cash Flow", column: 0 }),
                    target.tableCell("tbl-pnl", { row: "Free Cash Flow", column: "FY26E" }),
                  ],
                  dimOpacity: 0.3,
                  at: 0.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets, video: fps20 });

    // Steady hold on step 1 (t = 1.0s): header crisp (no tableHeaderRow override), O(R+C) overrides
    const fHold1 = tl.stateAt(20);
    expect(fHold1.type).toBe("frame");
    if (fHold1.type === "frame") {
      assertNoDuplicateOverrideTargets(fHold1.state);
      const ovs = fHold1.state.overrides ?? [];
      expect(ovs.some((o) => o.target.type === "tableHeaderRow")).toBe(false);
      // Untouched rows (0, 2, 3) must emit ZERO cell overrides (only row-level dimming)
      expect(
        ovs.filter(
          (o) =>
            o.target.type === "tableCell" &&
            (o.target.rowIndex === 0 || o.target.rowIndex === 2 || o.target.rowIndex === 3),
        ),
      ).toHaveLength(0);
      // Row 1: col 0 & col 2 at 1.0, col 1 at 0.30
      expect(effectiveTblPnlCellOp(fHold1.state, 1, 0)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlCellOp(fHold1.state, 1, 1)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlCellOp(fHold1.state, 1, 2)).toBeCloseTo(1.0, 9);
      // Untouched row 3 at 0.30
      expect(effectiveTblPnlCellOp(fHold1.state, 3, 2)).toBeCloseTo(0.3, 9);
    }

    // Cross-row handoff midpoint (t = 2.0s .. 2.4s = frames 40..48):
    // non-targeted cell col 1 on BOTH outgoing row 1 and incoming row 2 stays strictly at 0.30 (ZERO dark dip!)
    for (let f = 40; f <= 48; f += 1) {
      const u = tl.stateAt(f);
      expect(u.type).toBe("frame");
      if (u.type !== "frame") {
        continue;
      }
      assertNoDuplicateOverrideTargets(u.state);
      expect(effectiveTblPnlCellOp(u.state, 1, 1)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlCellOp(u.state, 2, 1)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlCellOp(u.state, 3, 0)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlCellOp(u.state, 0, 0)).toBeCloseTo(0.3, 9);
    }
  });

  it("Scenario 4: active emphasisBox draws progressively with easeOutCubic on entry, holds at progress=1, and dissolves opacity on release across box/underline/wash", () => {
    const targets = makeTrack2Targets();
    const sb = storyboard({
      defaults: {
        emphasisColor: "#1B6B63",
        emphasisWashColor: "#F5C54259",
        releaseDurationSec: 0.4,
        beatPauseSec: 0,
        sceneEndPauseSec: 0,
      },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 4.0,
              actions: [
                {
                  effect: "emphasisBox",
                  target: target.node("card-a"),
                  style: "wash",
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "emphasisBox",
                  target: target.node("card-b"),
                  style: "underline",
                  durationSec: 0.5,
                  at: 0.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets, video: fps20 });
    // t = 0.0: omitted (resting opening frame `{}`)
    const f0 = tl.stateAt(0);
    expect(f0.type === "frame" && f0.state).toEqual({});

    // t = 0.15s (frame 3, mid-draw of 0.35s default): progress in (0, 1), opacity === 1, wash uses default emphasisWashColor
    const f3 = tl.stateAt(3);
    expect(f3.type).toBe("frame");
    if (f3.type === "frame") {
      const eb = f3.state.emphasisBoxes?.[0];
      expect(eb?.style).toBe("wash");
      expect(eb?.fillColor).toBe("#F5C54259");
      expect(eb?.fillBlend).toBe("auto");
      expect(eb?.strokeColor).toBeUndefined();
      expect(eb?.opacity).toBe(1);
      expect(eb?.progress).toBeGreaterThan(0);
      expect(eb?.progress).toBeLessThan(1);
    }

    // t = 1.0s (frame 20, hold): progress === 1, opacity === 1
    const f20 = tl.stateAt(20);
    expect(f20.type).toBe("frame");
    if (f20.type === "frame") {
      expect(f20.state.emphasisBoxes?.[0]?.progress).toBe(1);
      expect(f20.state.emphasisBoxes?.[0]?.opacity).toBe(1);
    }

    // t = 2.2s (frame 44, mid-release of wash + mid-draw of underline):
    // wash has progress === 1 and opacity === 0.5; underline has 0 < progress < 1 and opacity === 1
    const f44 = tl.stateAt(44);
    expect(f44.type).toBe("frame");
    if (f44.type === "frame") {
      const wash = f44.state.emphasisBoxes?.find((e) => e.style === "wash");
      const ul = f44.state.emphasisBoxes?.find((e) => e.style === "underline");
      expect(wash?.progress).toBe(1);
      expect(wash?.opacity).toBeCloseTo(0.5, 6);
      expect(ul?.strokeColor).toBe("#1B6B63");
      expect(ul?.fillColor).toBeUndefined();
      expect(ul?.opacity).toBe(1);
      expect(ul?.progress).toBeGreaterThan(0);
      expect(ul?.progress).toBeLessThan(1);
    }
  });

  it("Scenario 5: nested diagram anchors apply top-down relative opacity without double-dimming or elementId clashes, and multi-target zoom frames the exact union rect", () => {
    const targets = makeTrack2Targets();
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-nested",
              durationSec: 4.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.diagramAnchor("arch", "childA"),
                  dimOpacity: 0.3,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "highlight",
                  targets: [
                    target.diagramAnchor("arch", "otherChild"),
                    target.diagramAnchor("arch", "stage5"),
                  ],
                  dimOpacity: 0.3,
                  at: 0.5,
                  until: "sceneEnd",
                },
                {
                  effect: "zoom",
                  targets: [
                    target.diagramAnchor("arch", "childA"),
                    target.diagramAnchor("arch", "stage5"),
                  ],
                  paddingPt: 10,
                  durationSec: 0.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets, video: fps20 });

    // Hold on step 1 (t = 1.0s = frame 20):
    // parent & childA stay at 1.0 (no override); childB & other dim to 0.3;
    // otherChild emits NO override (inherits 0.3 from `other` with ZERO double-dimming!);
    // dual-tagged stage5 emits `{ type: "node", id: "dual-stage5", opacity: 0.3 }`!
    const f20 = tl.stateAt(20);
    expect(f20.type).toBe("frame");
    if (f20.type === "frame") {
      assertNoDuplicateOverrideTargets(f20.state);
      const m = overridesMap(f20.state);
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "parent" })),
      ).toBeUndefined();
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "childA" })),
      ).toBeUndefined();
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "childB" }))?.opacity,
      ).toBeCloseTo(0.3, 9);
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "other" }))?.opacity,
      ).toBeCloseTo(0.3, 9);
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "otherChild" })),
      ).toBeUndefined();
      expect(m.get(frameTargetKey({ type: "node", id: "dual-stage5" }))?.opacity).toBeCloseTo(
        0.3,
        9,
      );
      expect(
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "stage5" })),
      ).toBeUndefined();

      // Verify exact multi-target union zoom rect:
      // childA = (500, 180, 70x80), stage5 = (740, 300, 120x60) -> union = (500, 180, 360x180), +10pt pad -> (490, 170, 380x200)
      // zoom = min(3.5, min(960/380, 540/200)) = 960/380 -> vw = 380, vh = 540 / (960/380) = 213.75
      expect(f20.state.camera?.rect.width).toBeCloseTo(380, 6);
      expect(f20.state.camera?.rect.height).toBeCloseTo(213.75, 6);
      expect(f20.state.camera?.rect.x).toBeCloseTo(490, 6);
      expect(f20.state.camera?.rect.y).toBeCloseTo(163.125, 6);
    }

    // Cross-subtree handoff midpoint (t = 2.2s = frame 44): childB stays strictly at effective 0.30!
    const f44 = tl.stateAt(44);
    expect(f44.type).toBe("frame");
    if (f44.type === "frame") {
      assertNoDuplicateOverrideTargets(f44.state);
      const m = overridesMap(f44.state);
      const opParent =
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "parent" }))?.opacity ??
        1;
      const opChildBRel =
        m.get(frameTargetKey({ type: "diagramAnchor", id: "arch", anchor: "childB" }))?.opacity ??
        1;
      expect(opParent).toBeCloseTo(0.65, 6);
      expect(opParent * opChildBRel).toBeCloseTo(0.3, 6);
    }
  });

  it("ACTION_EXCEEDS_BEAT clamps highlight and emphasisBox against transitionStartSec on a scene's final beat", () => {
    const baseTargets = makeTrack2Targets();
    const twoPageTargets: DocumentTargets = {
      pages: [
        ...baseTargets.pages,
        {
          page: 2,
          pageId: "p2",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "p2-card",
              kind: "box",
              astPath: "p2-card",
              rect: { x: 40, y: 40, width: 160, height: 80 },
            },
          ],
          spans: [],
        },
      ],
    };

    // Beat 0: durationSec = 1.0, pauseAfter = 0.6 -> endSec = 1.60s.
    // With fade(0.6s), transitionStartSec = 1.00s so beatLimit = 1.00s.
    // highlight at 0.90s ends ramp-in at 1.10s (between 1.00s and 1.60s).
    // emphasisBox at 0.70s (durationSec = 0.50s) ends draw at 1.20s (between 1.00s and 1.60s).
    const fadeAudit = auditVideoTimeline({
      storyboard: makeFinalBeatTransitionStoryboard({ type: "fade", durationSec: 0.6 }),
      targets: twoPageTargets,
      video: fps20,
    });
    expect(fadeAudit.hasErrors).toBe(false);
    const exceeds = fadeAudit.diagnostics.filter((d) => d.code === "ACTION_EXCEEDS_BEAT");
    expect(exceeds).toHaveLength(2);
    expect(exceeds).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          code: "ACTION_EXCEEDS_BEAT",
          severity: "warning",
          sceneIndex: 0,
          beatIndex: 0,
          pageId: "p1",
          target: "card-a",
          message: 'highlight ramp-in on "card-a" ends at 1.10s, exceeding beat limit 1.00s',
        }),
        expect.objectContaining({
          code: "ACTION_EXCEEDS_BEAT",
          severity: "warning",
          sceneIndex: 0,
          beatIndex: 0,
          pageId: "p1",
          target: "card-b",
          message: 'emphasisBox draw on "card-b" ends at 1.20s, exceeding beat limit 1.00s',
        }),
      ]),
    );

    // Control: with a cut transition (beatLimit === endSec === 1.60s), neither action exceeds the beat.
    const cutAudit = auditVideoTimeline({
      storyboard: makeFinalBeatTransitionStoryboard({ type: "cut" }),
      targets: twoPageTargets,
      video: fps20,
    });
    expect(cutAudit.hasErrors).toBe(false);
    expect(cutAudit.diagnostics.filter((d) => d.code === "ACTION_EXCEEDS_BEAT")).toHaveLength(0);
  });

  it("Scenario 4: canvas-aspect widescreen framing (>2.0x), kink-free geometric (cx, cy, logScale) interpolation, boundary clamping, and resting omission", () => {
    const pageW = 612;
    const pageH = 792;
    const vpW = 1920;
    const vpH = 1080;
    const restScale = Math.min(vpW / pageW, vpH / pageH);

    const letterTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "tearsheet",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "exhibit",
              kind: "box",
              astPath: "exhibit",
              rect: { x: 32, y: 240, width: 548, height: 260 },
            },
            {
              id: "corner",
              kind: "box",
              astPath: "corner",
              rect: { x: 480, y: 660, width: 100, height: 80 },
            },
          ],
          spans: [],
        },
      ],
    };

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.6 },
      scenes: [
        scene({
          pageId: "tearsheet",
          beats: [
            {
              id: "hold-rest",
              durationSec: 0.2,
              pauseAfter: 0,
              actions: [],
            },
            {
              id: "zoom-exhibit",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("exhibit"),
                  durationSec: 0.6,
                  paddingPt: 24,
                  maxZoom: 3.5,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "release-to-rest",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [],
            },
            {
              id: "zoom-corner",
              durationSec: 0.8,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("corner"),
                  durationSec: 0.4,
                  paddingPt: 16,
                  maxZoom: 3.5,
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
      targets: letterTargets,
      video: { widthPx: vpW, heightPx: vpH, fps: 30 },
    });

    const recoverEffScale = (rect: { width: number; height: number }): number =>
      Math.min(vpW / rect.width, vpH / rect.height);

    // 1. Resting beat omits camera completely.
    const fRestStart = tl.stateAt(0);
    expect(fRestStart.type).toBe("frame");
    if (fRestStart.type === "frame") {
      expect(fRestStart.state).toEqual({});
    }

    // 2. Target hold frame on 548pt exhibit zooms > 2.0x relative to restScale (and > 3.0px/pt effScale).
    // Beat 1 starts at 0.2s (frame 6), zoom duration 0.6s -> settled at 0.8s (frame 24).
    const fHold = tl.stateAt(24);
    expect(fHold.type).toBe("frame");
    let holdZoom = 1;
    if (fHold.type === "frame") {
      const rect = fHold.state.camera?.rect;
      expect(rect).toBeDefined();
      if (rect !== undefined) {
        const effScale = recoverEffScale(rect);
        holdZoom = effScale / restScale;
        expect(holdZoom).toBeGreaterThan(2.3);
        expect(effScale).toBeCloseTo(vpW / 596, 6);
        expect(rect.x).toBeGreaterThanOrEqual(0);
        expect(rect.y).toBeGreaterThanOrEqual(0);
        expect(rect.x + rect.width).toBeLessThanOrEqual(pageW + 1e-6);
        expect(rect.y + rect.height).toBeLessThanOrEqual(pageH + 1e-6);
      }
    }

    // 3. Zoom-in [6..24] and release [36..54]: verify resting matte-envelope bounds & page intersection,
    //    monotonic geometric effScale, and exact log-scale match to easeInOutCubic (zero aspect-switch kink).
    const vwRest = vpW / restScale;
    const restX0 = (pageW - vwRest) * 0.5;
    const restX1 = pageW - restX0;
    const zoomInScales: number[] = [];
    for (let f = 7; f <= 24; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const r = unit.state.camera?.rect;
        expect(r).toBeDefined();
        if (r !== undefined) {
          expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
          expect(r.y).toBeGreaterThanOrEqual(-1e-6);
          expect(r.width).toBeGreaterThan(0);
          expect(r.height).toBeGreaterThan(0);
          expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
          expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
          expect(r.x).toBeLessThan(pageW);
          expect(r.x + r.width).toBeGreaterThan(0);
          const effScale = recoverEffScale(r);
          const u = (f / 30 - 0.2) / 0.6;
          const expectedZoom = Math.pow(holdZoom, easeInOutCubic(Math.min(1, Math.max(0, u))));
          expect(effScale / restScale).toBeCloseTo(expectedZoom, 6);
          zoomInScales.push(effScale);
        }
      }
    }
    const zoomInFirst = zoomInScales[0];
    const zoomInLast = zoomInScales.at(-1);
    expect(zoomInFirst).toBeDefined();
    expect(zoomInLast).toBeDefined();
    if (zoomInFirst !== undefined && zoomInLast !== undefined) {
      assertMonotonic(zoomInScales, zoomInFirst, zoomInLast, "zoomInEffScale");
    }

    // Release beat starts at 1.2s (frame 36) and completes at 1.8s (frame 54).
    const releaseScales: number[] = [];
    for (let f = 36; f <= 53; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const r = unit.state.camera?.rect;
        expect(r).toBeDefined();
        if (r !== undefined) {
          expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
          expect(r.y).toBeGreaterThanOrEqual(-1e-6);
          expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
          expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
          expect(r.x).toBeLessThan(pageW);
          expect(r.x + r.width).toBeGreaterThan(0);
          const effScale = recoverEffScale(r);
          const u = (f / 30 - 1.2) / 0.6;
          const expectedZoom =
            holdZoom * Math.pow(1 / holdZoom, easeInOutCubic(Math.min(1, Math.max(0, u))));
          expect(effScale / restScale).toBeCloseTo(expectedZoom, 6);
          releaseScales.push(effScale);
        }
      }
    }
    const releaseFirst = releaseScales[0];
    const releaseLast = releaseScales.at(-1);
    expect(releaseFirst).toBeDefined();
    expect(releaseLast).toBeDefined();
    if (releaseFirst !== undefined && releaseLast !== undefined) {
      assertMonotonic(releaseScales, releaseFirst, releaseLast, "releaseEffScale");
    }

    // Resting frame after release (frame 54 = 1.8s) omits camera completely!
    const fAfterRelease = tl.stateAt(54);
    expect(fAfterRelease.type).toBe("frame");
    if (fAfterRelease.type === "frame") {
      expect(fAfterRelease.state).toEqual({});
    }

    // 4. Bottom-right corner zoom clamps wire rect strictly inside [0..612, 0..792].
    const fCorner = tl.stateAt(84); // 2.8s (beat 3 started at 2.2s, 0.4s zoom -> settled by 2.6s)
    expect(fCorner.type).toBe("frame");
    if (fCorner.type === "frame") {
      const r = fCorner.state.camera?.rect;
      expect(r).toBeDefined();
      if (r !== undefined) {
        expect(r.x).toBeGreaterThan(0);
        expect(r.y).toBeGreaterThan(0);
        expect(r.x + r.width).toBeCloseTo(pageW, 6);
        expect(r.y + r.height).toBeCloseTo(pageH, 6);
      }
    }
  });

  it("Scenario 8: applies tight inline span padding/radius defaults (and explicit overrides), routes mixed node+span highlights, zooms span union bbox, and triggers ATTENTION_BEFORE_ENTRANCE via ownerNodeId", () => {
    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 612, height: 792 },
          nodes: [
            {
              id: "thesis",
              kind: "stack",
              astPath: "pages[0].root",
              rect: { x: 32, y: 120, width: 260, height: 140 },
            },
            {
              id: "rating",
              kind: "box",
              astPath: "pages[0].root.children[1]",
              rect: { x: 340, y: 120, width: 180, height: 100 },
            },
          ],
          spans: [
            {
              id: "kpi-span",
              astPath: "pages[0].root.children[0].runs[1]",
              ownerNodeId: "thesis",
              text: "$4.1B backlog",
              rects: [
                { x: 180, y: 140, width: 100, height: 10 },
                { x: 32, y: 154, width: 90, height: 10 },
              ],
            },
            {
              id: "note-span",
              astPath: "pages[0].root.children[2].runs[0]",
              text: "standalone phrase",
              rects: [{ x: 32, y: 300, width: 120, height: 10 }],
            },
          ],
        },
      ],
    };

    // 1. Default padding/radius per style & target kind + explicit overrides + mixed node+span highlight + zoom.
    const sb = storyboard({
      defaults: { beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({
              id: "b0",
              durationSec: 1.0,
              actions: [
                // Span wash default: padding 1.5, radius 2.0
                { effect: "emphasisBox", target: target.span("kpi-span"), style: "wash" },
                // Span underline default: padding 1.0, radius 2.0
                { effect: "emphasisBox", target: target.span("note-span"), style: "underline" },
                // Mixed node + span highlight: node keeps 4.0/4.0, span gets 1.5/2.0
                {
                  effect: "highlight",
                  targets: [target.node("rating"), target.span("kpi-span")],
                  until: "nextBeat",
                },
                // Zoom frames union bbox of kpi-span's two line rects ({ x: 32, y: 140, w: 248, h: 24 })
                { effect: "zoom", target: target.span("kpi-span"), paddingPt: 12, maxZoom: 3.0 },
              ],
            }),
            beat({
              id: "b1",
              durationSec: 1.0,
              actions: [
                // Explicit padding/radius override on span emphasisBox & highlight
                {
                  effect: "emphasisBox",
                  target: target.span("kpi-span"),
                  style: "box",
                  padding: 3.5,
                  radius: 5.0,
                },
                {
                  effect: "highlight",
                  target: target.span("note-span"),
                  padding: 2.5,
                  radius: 3.0,
                },
              ],
            }),
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1920, heightPx: 1080, fps: 30 },
    });

    // Mid beat 0 (frame 18 = 0.6s): check span defaults, mixed node+span spotlight cutouts, and zoom center.
    const f0 = tl.stateAt(18);
    expect(f0.type).toBe("frame");
    if (f0.type === "frame") {
      expect(f0.state.emphasisBoxes).toHaveLength(2);
      const washBox = f0.state.emphasisBoxes?.find(
        (b) =>
          b.region.type === "target" &&
          b.region.target.type === "span" &&
          b.region.target.id === "kpi-span",
      );
      const ulBox = f0.state.emphasisBoxes?.find(
        (b) =>
          b.region.type === "target" &&
          b.region.target.type === "span" &&
          b.region.target.id === "note-span",
      );
      expect(washBox?.padding).toBe(1.5);
      expect(washBox?.radius).toBe(2.0);
      expect(ulBox?.padding).toBe(1.0);
      expect(ulBox?.radius).toBe(2.0);

      const cutouts = f0.state.spotlight?.cutouts ?? [];
      expect(cutouts).toHaveLength(2);
      const nodeCutout = cutouts.find(
        (c) =>
          c.region.type === "target" &&
          c.region.target.type === "node" &&
          c.region.target.id === "rating",
      );
      const spanCutout = cutouts.find(
        (c) =>
          c.region.type === "target" &&
          c.region.target.type === "span" &&
          c.region.target.id === "kpi-span",
      );
      expect(nodeCutout?.padding).toBe(4.0);
      expect(nodeCutout?.radius).toBe(4.0);
      expect(spanCutout?.padding).toBe(1.5);
      expect(spanCutout?.radius).toBe(2.0);

      // Zoom centers on the union bbox center (x = 156, y = 152) clamped inside page bounds.
      const cam = f0.state.camera?.rect;
      expect(cam).toBeDefined();
      if (cam !== undefined) {
        expect(cam.x).toBeLessThanOrEqual(32);
        expect(cam.x + cam.width).toBeGreaterThanOrEqual(280);
        expect(cam.y).toBeLessThanOrEqual(140);
        expect(cam.y + cam.height).toBeGreaterThanOrEqual(164);
      }
    }

    // Mid beat 1 (frame 48 = 1.6s): explicit overrides win over defaults.
    const f1 = tl.stateAt(48);
    expect(f1.type).toBe("frame");
    if (f1.type === "frame") {
      const boxEb = f1.state.emphasisBoxes?.find(
        (b) =>
          b.region.type === "target" &&
          b.region.target.type === "span" &&
          b.region.target.id === "kpi-span",
      );
      expect(boxEb?.padding).toBe(3.5);
      expect(boxEb?.radius).toBe(5.0);
      const noteCut = f1.state.spotlight?.cutouts.find(
        (c) =>
          c.region.type === "target" &&
          c.region.target.type === "span" &&
          c.region.target.id === "note-span",
      );
      expect(noteCut?.padding).toBe(2.5);
      expect(noteCut?.radius).toBe(3.0);
    }

    // 2. ATTENTION_BEFORE_ENTRANCE triggers when span's ownerNodeId enters in a later beat.
    const audit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              beat({
                id: "early-span",
                durationSec: 1.0,
                actions: [
                  { effect: "emphasisBox", target: target.span("kpi-span"), style: "wash" },
                  { effect: "emphasisBox", target: target.span("note-span"), style: "wash" },
                ],
              }),
              beat({
                id: "late-owner",
                durationSec: 1.0,
                actions: [{ effect: "reveal", target: target.node("thesis") }],
              }),
            ],
          }),
        ],
      }),
      targets,
      video: { widthPx: 1920, heightPx: 1080, fps: 30 },
    });
    expect(audit.hasErrors).toBe(false);
    const earlyWarnings = audit.diagnostics.filter((d) => d.code === "ATTENTION_BEFORE_ENTRANCE");
    expect(earlyWarnings).toHaveLength(1);
    expect(earlyWarnings[0]?.target).toBe('span("kpi-span")');
  });

  it("optical camera dolly tracks exact straight screen trajectories with zero page-edge overshoot across widescreen 16:9, native portrait, landscape-on-portrait, equal-zoom pans, time-reversal, and interrupted releases", () => {
    // 1. Widescreen 16:9 (1920x1080) on US Letter (612x792):
    //    - top-left corner zoom (`p5-stack`-like): includes `vw < pageW && viewX < 0` mid-flight,
    //      exact straight diagonal trajectory, exact time-reversal symmetry on release
    //    - top-band zoom (`p1-call`-like): `pageTop` stays pinned at `0.0px` on every frame
    //    - bottom-right corner zoom: asymmetric right matte mid-flight, settled strictly in-page
    //    - equal-zoom pan between two identical-size cards
    //    - interrupted mid-release pan
    {
      const pageW = 612;
      const pageH = 792;
      const vpW = 1920;
      const vpH = 1080;
      const restScale = Math.min(vpW / pageW, vpH / pageH);
      const vwRest = vpW / restScale;
      const restX0 = (pageW - vwRest) * 0.5;
      const restX1 = pageW - restX0;

      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-left",
                kind: "box",
                astPath: "tl",
                rect: { x: 32, y: 50, width: 260, height: 156 },
              },
              {
                id: "top-band",
                kind: "box",
                astPath: "tb",
                rect: { x: 32, y: 20, width: 548, height: 220 },
              },
              {
                id: "bot-right",
                kind: "box",
                astPath: "br",
                rect: { x: 340, y: 590, width: 240, height: 170 },
              },
              {
                id: "peer-left",
                kind: "box",
                astPath: "pl",
                rect: { x: 32, y: 340, width: 220, height: 160 },
              },
              {
                id: "peer-right",
                kind: "box",
                astPath: "pr",
                rect: { x: 360, y: 340, width: 220, height: 160 },
              },
            ],
            spans: [],
          },
        ],
      };

      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.6 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "tl-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-left"),
                      paddingPt: 14,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "tl-release",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [],
                },
                {
                  id: "tb-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-band"),
                      paddingPt: 8,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "tb-release",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [],
                },
                {
                  id: "br-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("bot-right"),
                      paddingPt: 14,
                      durationSec: 0.6,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "pl-zoom",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("peer-left"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "pr-equal-pan",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("peer-right"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "interrupted-release",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-left"),
                      paddingPt: 14,
                      delaySec: 0.3,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const collect = (startF: number, endF: number): CameraScreenSample[] => {
        const out: CameraScreenSample[] = [];
        for (let f = startF; f <= endF; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const r = u.state.camera?.rect;
            if (r !== undefined) {
              expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
              expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
              expect(r.y).toBeGreaterThanOrEqual(-1e-6);
              expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
              expect(r.width / r.height).toBeCloseTo(vpW / vpH, 6);
            }
            out.push(decodeCameraSample(r, pageW, pageH, vpW, vpH));
          }
        }
        return out;
      };

      // Top-left zoom [0..18] (0..0.6s) and release [30..48] (1.0..1.6s):
      const tlIn = collect(0, 18);
      const tlOut = collect(30, 48);
      assertStraightAndMonotonic(
        tlIn,
        [
          [0, 0],
          [pageW, 0],
          [0, pageH],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 top-left zoom-in",
      );
      assertStraightAndMonotonic(
        tlOut,
        [
          [0, 0],
          [pageW, 0],
          [0, pageH],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 top-left release",
      );
      // Must include mid-flight frames where `vw < pageW` AND `viewX < 0` (no kink at vw == pageW!).
      expect(tlIn.some((s) => s.vw < pageW && s.viewX < -1)).toBe(true);
      // Exact time-reversal symmetry: frame `i` of zoom-in matches frame `18 - i` of release!
      for (let i = 0; i <= 18; i += 1) {
        const a = tlIn[i];
        const b = tlOut[18 - i];
        expect(a).toBeDefined();
        expect(b).toBeDefined();
        if (a !== undefined && b !== undefined) {
          expect(a.effScale).toBeCloseTo(b.effScale, 6);
          expect(a.viewX).toBeCloseTo(b.viewX, 6);
          expect(a.viewY).toBeCloseTo(b.viewY, 6);
        }
      }

      // Top-band zoom [54..72] (1.8..2.4s): `pageTop` stays pinned at `0.0px` on EVERY frame!
      const tbIn = collect(54, 72);
      assertStraightAndMonotonic(
        tbIn,
        [
          [0, 0],
          [306, 130],
        ],
        pageW,
        pageH,
        "16:9 top-band zoom",
      );
      for (const sm of tbIn) {
        expect(-sm.viewY * sm.effScale).toBeCloseTo(0, 6);
      }

      // Bottom-right corner zoom [108..126] (3.6..4.2s): right matte mid-flight, settled strictly in-page.
      const brIn = collect(108, 126);
      assertStraightAndMonotonic(
        brIn,
        [
          [0, 0],
          [pageW, pageH],
          [460, 675],
        ],
        pageW,
        pageH,
        "16:9 bottom-right zoom",
      );
      expect(brIn.some((s) => s.vw < pageW && s.viewX + s.vw > pageW + 1)).toBe(true);
      const brSettled = brIn.at(-1);
      expect(brSettled?.viewX).toBeGreaterThanOrEqual(0);
      expect((brSettled?.viewX ?? 0) + (brSettled?.vw ?? 0)).toBeCloseTo(pageW, 6);

      // Equal-zoom pan [168..183] (5.6..6.1s): constant scale, exact straight horizontal pan.
      const eqPan = collect(168, 183);
      assertStraightAndMonotonic(
        eqPan,
        [
          [0, 0],
          [306, 420],
        ],
        pageW,
        pageH,
        "16:9 equal-zoom pan",
      );
      for (const sm of eqPan) {
        expect(sm.effScale).toBeCloseTo(eqPan[0]?.effScale ?? 0, 6);
      }

      // Interrupted mid-release [207..222] (6.9..7.4s): smooth optical dolly from mid-release pose.
      const intPan = collect(207, 222);
      assertStraightAndMonotonic(
        intPan,
        [
          [0, 0],
          [162, 128],
        ],
        pageW,
        pageH,
        "16:9 interrupted release",
      );
    }

    // 2. Native portrait (1080x1398) on US Letter (612x792): beat-to-beat zoom change with zero overshoot.
    {
      const pageW = 612;
      const pageH = 792;
      const vpW = 1080;
      const vpH = 1398;
      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-card",
                kind: "box",
                astPath: "a",
                rect: { x: 32, y: 20, width: 260, height: 220 },
              },
              {
                id: "wide-table",
                kind: "box",
                astPath: "b",
                rect: { x: 32, y: 360, width: 548, height: 180 },
              },
            ],
            spans: [],
          },
        ],
      };
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "b0",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-card"),
                      paddingPt: 14,
                      durationSec: 0.5,
                      until: "nextBeat",
                    },
                  ],
                },
                {
                  id: "b1",
                  durationSec: 0.8,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("wide-table"),
                      paddingPt: 8,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const s0Samples: CameraScreenSample[] = [];
      for (let f = 0; f <= 15; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          s0Samples.push(decodeCameraSample(u.state.camera?.rect, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        s0Samples,
        [
          [0, 0],
          [pageW, pageH],
          [162, 130],
        ],
        pageW,
        pageH,
        "portrait beat 0",
      );

      const s1Samples: CameraScreenSample[] = [];
      for (let f = 24; f <= 39; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          s1Samples.push(decodeCameraSample(u.state.camera?.rect, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        s1Samples,
        [
          [0, 0],
          [pageW, pageH],
          [306, 450],
        ],
        pageW,
        pageH,
        "portrait beat 1",
      );
    }

    // 3. Landscape page (792x612) on Portrait canvas (1080x1920): symmetric vertical letterboxing.
    {
      const pageW = 792;
      const pageH = 612;
      const vpW = 1080;
      const vpH = 1920;
      const restScale = Math.min(vpW / pageW, vpH / pageH);
      const vhRest = vpH / restScale;
      const restY0 = (pageH - vhRest) * 0.5;
      const restY1 = pageH - restY0;

      const targets: DocumentTargets = {
        pages: [
          {
            page: 1,
            pageId: "p1",
            size: { width: pageW, height: pageH },
            nodes: [
              {
                id: "top-box",
                kind: "box",
                astPath: "t",
                rect: { x: 40, y: 20, width: 180, height: 180 },
              },
            ],
            spans: [],
          },
        ],
      };
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "v0",
                  durationSec: 1.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("top-box"),
                      paddingPt: 10,
                      durationSec: 0.6,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: { widthPx: vpW, heightPx: vpH, fps: 30 },
      });

      const vSamples: CameraScreenSample[] = [];
      for (let f = 0; f <= 18; f += 1) {
        const u = tl.stateAt(f);
        if (u.type === "frame") {
          const r = u.state.camera?.rect;
          if (r !== undefined) {
            expect(r.x).toBeGreaterThanOrEqual(-1e-6);
            expect(r.x + r.width).toBeLessThanOrEqual(pageW + 1e-6);
            expect(r.y).toBeGreaterThanOrEqual(restY0 - 1e-6);
            expect(r.y + r.height).toBeLessThanOrEqual(restY1 + 1e-6);
          }
          vSamples.push(decodeCameraSample(r, pageW, pageH, vpW, vpH));
        }
      }
      assertStraightAndMonotonic(
        vSamples,
        [
          [0, 0],
          [pageW, pageH],
          [130, 110],
        ],
        pageW,
        pageH,
        "9:16 vertical letterbox",
      );
      expect(vSamples.some((s) => s.vh < pageH && s.viewY < -1)).toBe(true);
    }
  });

  it("Intra-beat Zoom Scenario 3: 3-stop abutting pan (A -> B -> C) scales with speechDurationSec, preserves equal-zoom horizontal motion with zero bounce, is order-independent, and avoids LONG_STATIC_HOLD", () => {
    const pageW = 612;
    const pageH = 792;
    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "node-a",
              kind: "box",
              astPath: "a",
              rect: { x: 32, y: 80, width: 160, height: 100 },
            },
            {
              id: "node-b",
              kind: "box",
              astPath: "b",
              rect: { x: 180, y: 180, width: 320, height: 360 },
            },
            {
              id: "node-c",
              kind: "box",
              astPath: "c",
              rect: { x: 400, y: 520, width: 140, height: 90 },
            },
          ],
          spans: [],
        },
      ],
    };

    const slice1 = { x: 32, y: 80, width: 290, height: 252 } as const;
    const slice2 = { x: 161, y: 80, width: 290, height: 252 } as const;
    const slice3 = { x: 290, y: 80, width: 290, height: 252 } as const;

    const orderedActions = [
      {
        effect: "zoom" as const,
        rect: slice1,
        paddingPt: 10,
        at: 0,
        untilAt: 0.35,
        durationSec: 0.5,
      },
      {
        effect: "zoom" as const,
        rect: slice2,
        paddingPt: 10,
        at: 0.35,
        untilAt: 0.68,
        durationSec: 0.5,
      },
      {
        effect: "zoom" as const,
        rect: slice3,
        paddingPt: 10,
        at: 0.68,
        until: "nextBeat" as const,
        durationSec: 0.5,
      },
    ] as const;
    const shuffledActions = [orderedActions[2], orderedActions[0], orderedActions[1]] as const;

    for (const video of [
      { widthPx: 1920, heightPx: 1080, fps: 30 },
      { widthPx: 1080, heightPx: 1398, fps: 30 },
    ] as const) {
      for (const speechSec of [4.0, 8.0] as const) {
        const tlOrdered = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.3 },
            scenes: [
              scene({
                pageId: "p1",
                beats: [
                  {
                    id: "pan",
                    caption: "Left to right flow.",
                    durationSec: speechSec,
                    pauseAfter: 0.5,
                    actions: orderedActions,
                  },
                ],
              }),
            ],
          }),
          targets,
          video,
        });

        const tlShuffled = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.3 },
            scenes: [
              scene({
                pageId: "p1",
                beats: [
                  {
                    id: "pan",
                    caption: "Left to right flow.",
                    durationSec: speechSec,
                    pauseAfter: 0.5,
                    actions: shuffledActions,
                  },
                ],
              }),
            ],
          }),
          targets,
          video,
        });

        // Order-independence: bit-identical renderPlan and every frame state
        expect(tlShuffled.renderPlan).toEqual(tlOrdered.renderPlan);

        const t1 = 0.35 * speechSec;
        const t2 = 0.68 * speechSec;
        const fHold1 = Math.round((t1 - 0.1) * video.fps);
        const fHandoff1Start = Math.floor(t1 * video.fps);
        const fHandoff1End = Math.ceil((t1 + 0.5) * video.fps);
        const fHold2 = Math.round((t2 - 0.1) * video.fps);
        const fHandoff2Start = Math.floor(t2 * video.fps);
        const fHandoff2End = Math.ceil((t2 + 0.5) * video.fps);
        const fHold3 = Math.round((t2 + 0.6) * video.fps);

        const sampleAt = (frame: number): CameraScreenSample => {
          const u = tlOrdered.stateAt(frame);
          expect(u.type).toBe("frame");
          return decodeCameraSample(
            u.type === "frame" ? u.state.camera?.rect : undefined,
            pageW,
            pageH,
            video.widthPx,
            video.heightPx,
          );
        };

        const sA = sampleAt(fHold1);
        const sB = sampleAt(fHold2);
        const sC = sampleAt(fHold3);

        // Equal-zoom horizontal pan: identical scale and viewY, strictly increasing viewX
        expect(sB.effScale).toBeCloseTo(sA.effScale, 6);
        expect(sC.effScale).toBeCloseTo(sA.effScale, 6);
        expect(sB.viewY).toBeCloseTo(sA.viewY, 6);
        expect(sC.viewY).toBeCloseTo(sA.viewY, 6);
        expect(sB.viewX).toBeGreaterThan(sA.viewX + 20);
        expect(sC.viewX).toBeGreaterThan(sB.viewX + 20);

        // Verify handoff A -> B at exactly 0.35 * speechSec with zero zoom-out bounce
        const pan1: CameraScreenSample[] = [];
        for (let f = fHandoff1Start; f <= fHandoff1End; f += 1) {
          const s = sampleAt(f);
          expect(s.effScale).toBeCloseTo(sA.effScale, 6);
          expect(s.viewY).toBeCloseTo(sA.viewY, 6);
          pan1.push(s);
        }
        expect(pan1[0]?.viewX).toBeCloseTo(sA.viewX, 5);
        expect(pan1[1]?.viewX).toBeGreaterThan(sA.viewX + 1e-4);
        expect(pan1.at(-2)?.viewX).toBeLessThan(sB.viewX - 1e-4);
        expect(pan1.at(-1)?.viewX).toBeCloseTo(sB.viewX, 5);
        assertStraightAndMonotonic(
          pan1,
          [
            [306, 206],
            [0, 0],
          ],
          pageW,
          pageH,
          `pan1 ${video.widthPx}x${video.heightPx} speech=${speechSec}`,
        );

        // Verify handoff B -> C at exactly 0.68 * speechSec with zero zoom-out bounce
        const pan2: CameraScreenSample[] = [];
        for (let f = fHandoff2Start; f <= fHandoff2End; f += 1) {
          const s = sampleAt(f);
          expect(s.effScale).toBeCloseTo(sA.effScale, 6);
          expect(s.viewY).toBeCloseTo(sA.viewY, 6);
          pan2.push(s);
        }
        expect(pan2[0]?.viewX).toBeCloseTo(sB.viewX, 5);
        expect(pan2[1]?.viewX).toBeGreaterThan(sB.viewX + 1e-4);
        expect(pan2.at(-2)?.viewX).toBeLessThan(sC.viewX - 1e-4);
        expect(pan2.at(-1)?.viewX).toBeCloseTo(sC.viewX, 5);
        assertStraightAndMonotonic(
          pan2,
          [
            [306, 206],
            [pageW, pageH],
          ],
          pageW,
          pageH,
          `pan2 ${video.widthPx}x${video.heightPx} speech=${speechSec}`,
        );
      }
    }

    // Unequal-zoom A -> B -> C abutting pan stays strictly within [min(z_from, z_to), max(z_from, z_to)]
    {
      const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
      const tlUnequal = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "unequal-pan",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("node-a"),
                      paddingPt: 12,
                      at: 0,
                      untilAt: 0.35,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("node-b"),
                      paddingPt: 12,
                      at: 0.35,
                      untilAt: 0.68,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("node-c"),
                      paddingPt: 12,
                      at: 0.68,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const sampleAt = (frame: number): CameraScreenSample => {
        const u = tlUnequal.stateAt(frame);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video.widthPx,
          video.heightPx,
        );
      };

      const zA = sampleAt(36).effScale;
      const zB = sampleAt(72).effScale;
      const zC = sampleAt(110).effScale;
      expect(zA).toBeGreaterThan(zB + 0.1);
      expect(zC).toBeGreaterThan(zB + 0.1);

      const seg1: CameraScreenSample[] = [];
      for (let f = 42; f <= 57; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zA, zB) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zA, zB) + 1e-6);
        seg1.push(s);
      }
      assertStraightAndMonotonic(seg1, [[200, 200]], pageW, pageH, "unequal A->B");

      const seg2: CameraScreenSample[] = [];
      for (let f = 81; f <= 97; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zB, zC) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zB, zC) + 1e-6);
        seg2.push(s);
      }
      assertStraightAndMonotonic(seg2, [[350, 400]], pageW, pageH, "unequal B->C");
    }

    // Long 10s beat: single zoom triggers LONG_STATIC_HOLD, while 3-stop pan deduplicates static holds & clears LONG_STATIC_HOLD
    {
      const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
      const singleAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "long-single",
                  durationSec: 10.0,
                  pauseAfter: 0.4,
                  actions: [
                    {
                      effect: "zoom",
                      rect: slice1,
                      paddingPt: 10,
                      durationSec: 0.5,
                      until: "sceneEnd",
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });
      expect(singleAudit.diagnostics.some((d) => d.code === "LONG_STATIC_HOLD")).toBe(true);

      const panSb = storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "long-pan",
                durationSec: 10.0,
                pauseAfter: 0.4,
                actions: orderedActions,
              },
            ],
          }),
        ],
      });
      const panAudit = auditVideoTimeline({ storyboard: panSb, targets, video });
      expect(panAudit.hasErrors).toBe(false);
      expect(panAudit.diagnostics.some((d) => d.code === "LONG_STATIC_HOLD")).toBe(false);

      const panTl = solveVideoTimeline({ storyboard: panSb, targets, video });
      const staticRuns = panTl.renderPlan.filter((r) => r.isStaticHold && r.repeatCount > 10);
      expect(staticRuns.length).toBeGreaterThanOrEqual(3);
      expect(panTl.uniqueRenderUnits).toBeLessThan(panTl.totalFrames);
    }
  });

  it("Intra-beat Zoom Scenario 4: handles mid-beat release, gapped re-zoom, mid-release interrupt, A -> B -> A return, and identical-pose A -> A steady hold", () => {
    const pageW = 612;
    const pageH = 792;
    const video = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
    const targets: DocumentTargets = {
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
              rect: { x: 40, y: 100, width: 220, height: 140 },
            },
            {
              id: "card-b",
              kind: "box",
              astPath: "b",
              rect: { x: 340, y: 420, width: 220, height: 140 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Single mid-beat release (`at: 0, untilAt: 0.5`) zooms in, holds, releases over [2.0, 2.3], and holds `{}`
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-release",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const holdUnit = tl.stateAt(30); // t=1.0s
      expect(holdUnit.type).toBe("frame");
      if (holdUnit.type === "frame") {
        expect(holdUnit.state.camera).toBeDefined();
      }
      // Mid-release (t=2.15s = frame 64..65): strictly between zoomed and resting
      const relMidUnit = tl.stateAt(65);
      expect(relMidUnit.type).toBe("frame");
      if (relMidUnit.type === "frame" && holdUnit.type === "frame") {
        expect(relMidUnit.state.camera).toBeDefined();
        expect(relMidUnit.state.camera?.rect.width).toBeGreaterThan(
          holdUnit.state.camera?.rect.width ?? 0,
        );
      }
      // Post-release [t=2.3s (frame 69) .. end]: exact resting `{}` (`camera === undefined`)
      for (let f = 69; f < tl.totalFrames; f += 1) {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          expect(u.state).toEqual({});
          expect(u.state.camera).toBeUndefined();
        }
      }
    }

    // 2. Gapped re-zoom (`at: 0, untilAt: 0.3` and `at: 0.7`) returns cleanly to resting `{}` between stops
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "gapped",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.3,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.7,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      // Stop 1 settled at t=0.8s (frame 24)
      const s1 = tl.stateAt(24);
      expect(s1.type === "frame" && s1.state.camera !== undefined).toBe(true);
      // Gap resting hold [t=1.5s (frame 45) .. t=2.8s (frame 84)]: exact `{}`
      for (let f = 45; f <= 84; f += 1) {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          expect(u.state).toEqual({});
        }
      }
      // Stop 2 zooms in over [2.8s..3.3s] and holds at t=3.5s (frame 105)
      const s2 = tl.stateAt(105);
      expect(s2.type).toBe("frame");
      if (s2.type === "frame" && s1.type === "frame") {
        expect(s2.state.camera).toBeDefined();
        expect(s2.state.camera?.rect.y).toBeGreaterThan((s1.state.camera?.rect.y ?? 0) + 100);
      }
    }

    // 3. Mid-release interruption (`untilAt: 0.3` with `at: 0.35` inside [1.2s, 1.6s] release -> exact t=1.4s = frame 42)
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.4 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-release-int",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.3,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.35,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const sampleAt = (f: number): CameraScreenSample => {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video.widthPx,
          video.heightPx,
        );
      };

      // Exact C0 continuity at the midpoint of release (t=1.4s = frame 42, u=0.5 => zoom = sqrt(zoomA * 1))
      const restScale = video.heightPx / pageH;
      const stop1Scale = sampleAt(24).effScale;
      const atInt = sampleAt(42);
      const expectedMidReleaseScale = restScale * Math.sqrt(stop1Scale / restScale);
      expect(atInt.effScale).toBeCloseTo(expectedMidReleaseScale, 5);
      expect(atInt.effScale).toBeLessThan(stop1Scale - 0.1);
      expect(atInt.effScale).toBeGreaterThan(restScale + 0.1);

      const preIntSamples: CameraScreenSample[] = [];
      for (let f = 36; f <= 42; f += 1) {
        preIntSamples.push(sampleAt(f));
      }
      assertStraightAndMonotonic(preIntSamples, [[306, 396]], pageW, pageH, "mid-release pre-int");

      const postIntSamples: CameraScreenSample[] = [];
      for (let f = 42; f <= 57; f += 1) {
        postIntSamples.push(sampleAt(f));
      }
      assertStraightAndMonotonic(
        postIntSamples,
        [[306, 396]],
        pageW,
        pageH,
        "mid-release post-int",
      );
      // Smooth reversal at frame 42 without discontinuity: releasing down into frame 42, then zooming back up
      expect(preIntSamples.at(-2)?.effScale).toBeGreaterThan(atInt.effScale);
      expect(postIntSamples[1]?.effScale).toBeGreaterThan(atInt.effScale);
    }

    // 4. A -> B -> A return pan within one beat
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "aba",
                  durationSec: 3.0,
                  pauseAfter: 0.3,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.33,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-b"),
                      paddingPt: 16,
                      at: 0.33,
                      untilAt: 0.66,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0.66,
                      until: "sceneEnd",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      const uA1 = tl.stateAt(20); // t=0.67s
      const uB = tl.stateAt(50); // t=1.67s
      const uA2 = tl.stateAt(85); // t=2.83s
      expect(uA1.type).toBe("frame");
      expect(uB.type).toBe("frame");
      expect(uA2.type).toBe("frame");
      if (uA1.type === "frame" && uB.type === "frame" && uA2.type === "frame") {
        expect(uA1.state.camera).toBeDefined();
        expect(uB.state.camera).not.toEqual(uA1.state.camera);
        expect(uA2.state.camera).toEqual(uA1.state.camera);
      }
    }

    // 5. Identical-pose A -> A abutting handoff holds steadily with zero bounce and zero redundant move segments
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "aa",
                  durationSec: 4.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.5,
                    },
                    {
                      effect: "zoom",
                      target: target.node("card-a"),
                      paddingPt: 16,
                      at: 0.5,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video,
      });

      // After initial 0.5s zoom-in (frame 15), ALL remaining frames [15..134] coalesce into ONE static hold!
      const settledUnit = tl.stateAt(15);
      expect(settledUnit.type).toBe("frame");
      for (let f = 15; f < tl.totalFrames; f += 1) {
        expect(tl.stateAt(f)).toEqual(settledUnit);
      }
      const lastRun = tl.renderPlan.at(-1);
      expect(lastRun?.isStaticHold).toBe(true);
      expect(lastRun?.startFrame).toBe(15);
      expect(lastRun?.repeatCount).toBe(tl.totalFrames - 15);
    }
  });

  it("Intra-beat Zoom Scenario 5: handles mid-flight interruption, cross-beat pauseAfter=0 handoffs, final-beat transition semantics (sceneEnd/nextBeat/untilAt=1.0), and timing diagnostics", () => {
    const pageW = 612;
    const pageH = 792;
    const video16x9 = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;
    const restScale = Math.min(video16x9.widthPx / pageW, video16x9.heightPx / pageH);
    const vwRest = video16x9.widthPx / restScale;
    const restX0 = (pageW - vwRest) * 0.5;
    const restX1 = pageW - restX0;

    const targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "left-card",
              kind: "box",
              astPath: "l",
              rect: { x: 32, y: 60, width: 200, height: 140 },
            },
            {
              id: "right-card",
              kind: "box",
              astPath: "r",
              rect: { x: 380, y: 560, width: 200, height: 140 },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: pageW, height: pageH },
          nodes: [
            {
              id: "p2-box",
              kind: "box",
              astPath: "p2",
              rect: { x: 100, y: 100, width: 200, height: 120 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Mid-flight interruption: Stop 1 (durationSec: 0.6) interrupted at at=0.1 (t=0.4s) across 16:9 side mattes
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "mid-flight",
                  durationSec: 4.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.1,
                      durationSec: 0.6,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.1,
                      until: "sceneEnd",
                      durationSec: 0.6,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const collect = (a: number, b: number): CameraScreenSample[] => {
        const out: CameraScreenSample[] = [];
        for (let f = a; f <= b; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const r = u.state.camera?.rect;
            if (r !== undefined) {
              expect(r.x).toBeGreaterThanOrEqual(restX0 - 1e-6);
              expect(r.x + r.width).toBeLessThanOrEqual(restX1 + 1e-6);
              expect(r.y).toBeGreaterThanOrEqual(-1e-6);
              expect(r.y + r.height).toBeLessThanOrEqual(pageH + 1e-6);
              expect(r.x).toBeLessThan(pageW);
              expect(r.x + r.width).toBeGreaterThan(0);
            }
            out.push(decodeCameraSample(r, pageW, pageH, video16x9.widthPx, video16x9.heightPx));
          }
        }
        return out;
      };

      const preSeg = collect(0, 12); // [0..0.4s]
      const postSeg = collect(12, 30); // [0.4..1.0s]
      assertStraightAndMonotonic(
        preSeg,
        [
          [0, 0],
          [132, 130],
        ],
        pageW,
        pageH,
        "mid-flight pre-interrupt",
      );
      assertStraightAndMonotonic(
        postSeg,
        [
          [pageW, pageH],
          [480, 630],
        ],
        pageW,
        pageH,
        "mid-flight post-interrupt",
      );

      // Pin exact analytical optical-dolly pose at interrupt instant t = 0.4s (u = 2/3 along rest -> left-card)
      const intPose = preSeg.at(-1);
      const nextPose = postSeg[1];
      const settledRight = postSeg.at(-1);
      expect(intPose).toBeDefined();
      expect(nextPose).toBeDefined();
      expect(settledRight).toBeDefined();
      if (intPose !== undefined && nextPose !== undefined && settledRight !== undefined) {
        const stop1MaxZoom = 3.5;
        const stop1Vh = pageH / stop1MaxZoom;
        const stop1ViewY = 130 - stop1Vh * 0.5;
        const eMid = easeInOutCubic(0.4 / 0.6);
        const logRatio = Math.log(stop1MaxZoom);
        const expectedZoomMid = Math.exp(eMid * logRatio);
        const alphaMid = Math.expm1(-eMid * logRatio) / Math.expm1(-logRatio);
        const expectedViewXMid = lerp(restX0, 0, alphaMid);
        const expectedViewYMid = lerp(0, stop1ViewY, alphaMid);

        expect(intPose.effScale).toBeCloseTo(restScale * expectedZoomMid, 5);
        expect(intPose.viewX).toBeCloseTo(expectedViewXMid, 5);
        expect(intPose.viewY).toBeCloseTo(expectedViewYMid, 5);
        // Still inside the asymmetric left matte at t = 0.4s while progressed significantly from rest
        expect(intPose.effScale).toBeGreaterThan(restScale + 0.1);
        expect(intPose.viewX).toBeGreaterThan(restX0 + 1);
        expect(intPose.viewX).toBeLessThan(0);

        // Next frame advances smoothly toward right-card from that exact mid-flight pose (no jump at frame 12)
        expect(nextPose.viewX).toBeGreaterThan(intPose.viewX + 1e-4);
        expect(nextPose.viewY).toBeGreaterThan(intPose.viewY + 1e-4);
        expect(nextPose.effScale).toBeGreaterThan(intPose.effScale + 1e-4);

        // Final settled pose lands strictly inside [0, pageW] framing right-card
        expect(settledRight.viewX).toBeGreaterThan(0);
        expect(settledRight.viewX + settledRight.vw).toBeLessThanOrEqual(pageW + 1e-6);
        expect(settledRight.viewY).toBeGreaterThan(0);
        expect(settledRight.viewY + settledRight.vh).toBeLessThanOrEqual(pageH + 1e-6);
      }
    }

    // 2. Cross-beat abutting handoff with pauseAfter === 0 (`untilAt: 1.0` -> `at: 0`): zero zoom-out bounce
    {
      const tl = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "cb-0",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 1.0,
                      durationSec: 0.5,
                    },
                  ],
                },
                {
                  id: "cb-1",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0,
                      until: "sceneEnd",
                      durationSec: 0.5,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const sampleAt = (f: number): CameraScreenSample => {
        const u = tl.stateAt(f);
        expect(u.type).toBe("frame");
        return decodeCameraSample(
          u.type === "frame" ? u.state.camera?.rect : undefined,
          pageW,
          pageH,
          video16x9.widthPx,
          video16x9.heightPx,
        );
      };

      const zLeft = sampleAt(45).effScale;
      const zRight = sampleAt(90).effScale;
      const crossSamples: CameraScreenSample[] = [];
      for (let f = 60; f <= 75; f += 1) {
        const s = sampleAt(f);
        expect(s.effScale).toBeGreaterThanOrEqual(Math.min(zLeft, zRight) - 1e-6);
        expect(s.effScale).toBeLessThanOrEqual(Math.max(zLeft, zRight) + 1e-6);
        crossSamples.push(s);
      }
      assertStraightAndMonotonic(crossSamples, [[306, 396]], pageW, pageH, "cross-beat pause=0");
    }

    // 3. Final beat outgoing fade & slide transition semantics: until: "sceneEnd" vs "nextBeat" vs untilAt: 1.0
    for (const transition of [
      { type: "fade" as const, durationSec: 0.3 },
      { type: "slide" as const, direction: "left" as const, durationSec: 0.3 },
    ]) {
      // 3a. until: "sceneEnd" preserves Stop 2 camera on fromState without premature earlier-stop dip
      const tlSceneEnd = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              transition,
              beats: [
                {
                  id: "fin-se",
                  durationSec: 2.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.5,
                      until: "sceneEnd",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
            scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
          ],
        }),
        targets,
        video: video16x9,
      });

      const sc0 = tlSceneEnd.scenes[0];
      expect(sc0).toBeDefined();
      if (sc0 !== undefined) {
        const settled2 = tlSceneEnd.stateAt(sc0.transitionStartFrame - 1);
        const trUnit = tlSceneEnd.stateAt(sc0.transitionStartFrame);
        expect(settled2.type).toBe("frame");
        expect(trUnit.type).toBe("transition");
        if (settled2.type === "frame" && trUnit.type === "transition") {
          expect(settled2.state.camera).toBeDefined();
          expect(trUnit.transition.fromState?.camera).toEqual(settled2.state.camera);
        }
        // Zero premature dip at handoff t=1.0s (frames 28..44)
        for (let f = 28; f <= 44; f += 1) {
          const u = tlSceneEnd.stateAt(f);
          expect(u.type === "frame" && u.state.camera !== undefined).toBe(true);
        }
      }

      // 3b. until: "nextBeat" releases cleanly before transitionStartSec -> fromState.camera === undefined
      const tlNextBeat = solveVideoTimeline({
        storyboard: storyboard({
          defaults: { releaseDurationSec: 0.3 },
          scenes: [
            scene({
              pageId: "p1",
              transition,
              beats: [
                {
                  id: "fin-nb",
                  durationSec: 2.0,
                  pauseAfter: 0.5,
                  actions: [
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      paddingPt: 14,
                      at: 0,
                      untilAt: 0.5,
                      durationSec: 0.4,
                    },
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      paddingPt: 14,
                      at: 0.5,
                      until: "nextBeat",
                      durationSec: 0.4,
                    },
                  ],
                },
              ],
            }),
            scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
          ],
        }),
        targets,
        video: video16x9,
      });
      const trNb = tlNextBeat.stateAt(tlNextBeat.scenes[0]?.transitionStartFrame ?? 0);
      expect(trNb.type).toBe("transition");
      if (trNb.type === "transition") {
        expect(trNb.transition.fromState?.camera).toBeUndefined();
      }

      // 3c. untilAt: 1.0 clamps relEnd to transitionStartSec -> fromState.camera === undefined
      //     (verify both pauseAfter > transitionDur and exact pauseAfter === transitionDur)
      for (const pauseAfter of [0.5, 0.3] as const) {
        const tlUntilAt1 = solveVideoTimeline({
          storyboard: storyboard({
            defaults: { releaseDurationSec: 0.4 },
            scenes: [
              scene({
                pageId: "p1",
                transition,
                beats: [
                  {
                    id: `fin-u1-${pauseAfter}`,
                    durationSec: 2.0,
                    pauseAfter,
                    actions: [
                      {
                        effect: "zoom",
                        target: target.node("left-card"),
                        paddingPt: 14,
                        at: 0,
                        untilAt: 0.5,
                        durationSec: 0.4,
                      },
                      {
                        effect: "zoom",
                        target: target.node("right-card"),
                        paddingPt: 14,
                        at: 0.5,
                        untilAt: 1.0,
                        durationSec: 0.4,
                      },
                    ],
                  },
                ],
              }),
              scene({ pageId: "p2", beats: [{ id: "next", durationSec: 1.0, pauseAfter: 0 }] }),
            ],
          }),
          targets,
          video: video16x9,
        });
        const trU1 = tlUntilAt1.stateAt(tlUntilAt1.scenes[0]?.transitionStartFrame ?? 0);
        expect(trU1.type).toBe("transition");
        if (trU1.type === "transition") {
          expect(trU1.transition.fromState?.camera).toBeUndefined();
        }
      }
    }

    // 4. Timing diagnostics: INVALID_BEAT_TIMING on silent beat, ACTION_EXCEEDS_BEAT on late fractional zoom,
    //    and ATTENTION_BEFORE_ENTRANCE when fractional zoom precedes target entrance
    {
      const silentAtAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "silent-at",
                  pauseAfter: 1.0,
                  actions: [{ effect: "zoom", target: target.node("left-card"), at: 0.2 }],
                },
                {
                  id: "silent-until-at",
                  pauseAfter: 1.0,
                  actions: [{ effect: "zoom", target: target.node("right-card"), untilAt: 0.5 }],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });
      expect(silentAtAudit.hasErrors).toBe(true);
      const timingErrs = silentAtAudit.diagnostics.filter(
        (d) => d.code === "INVALID_BEAT_TIMING" && d.severity === "error",
      );
      expect(timingErrs).toHaveLength(2);

      const warnAudit = auditVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                {
                  id: "warn-beat",
                  durationSec: 2.0,
                  pauseAfter: 0,
                  actions: [
                    // Starts at 0.2 * 2.0 = 0.4s before reveal at delaySec = 0.8s -> ATTENTION_BEFORE_ENTRANCE
                    {
                      effect: "zoom",
                      target: target.node("left-card"),
                      at: 0.2,
                      untilAt: 0.85,
                      durationSec: 0.3,
                    },
                    {
                      effect: "reveal",
                      target: target.node("left-card"),
                      delaySec: 0.8,
                      durationSec: 0.3,
                    },
                    // Starts at 0.85 * 2.0 = 1.7s, duration 0.6s -> ends 2.3s > beatLimit 2.0s -> ACTION_EXCEEDS_BEAT
                    {
                      effect: "zoom",
                      target: target.node("right-card"),
                      at: 0.85,
                      until: "sceneEnd",
                      durationSec: 0.6,
                    },
                  ],
                },
              ],
            }),
          ],
        }),
        targets,
        video: video16x9,
      });
      expect(warnAudit.hasErrors).toBe(false);
      expect(
        warnAudit.diagnostics.filter(
          (d) => d.code === "ACTION_EXCEEDS_BEAT" && d.severity === "warning",
        ),
      ).toHaveLength(1);
      expect(
        warnAudit.diagnostics.filter(
          (d) => d.code === "ATTENTION_BEFORE_ENTRANCE" && d.severity === "warning",
        ),
      ).toHaveLength(1);
    }
  });

  it("emits FrameState overrides, page-level SpotlightSpec, EmphasisBox, and CameraSpec for SVG node and svgElement actions (Scenario 7)", () => {
    const svgTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "cover",
          size: { width: 960, height: 540 },
          spans: [],
          nodes: [
            {
              id: "title",
              kind: "text",
              astPath: "pages[0].root.children[0]",
              rect: { x: 40, y: 20, width: 320, height: 32 },
            },
            {
              id: "hero-svg",
              kind: "image",
              astPath: "pages[0].root.children[1]",
              rect: { x: 100, y: 80, width: 760, height: 420 },
              detail: {
                type: "image",
                format: "svg",
                svgElements: [
                  {
                    id: "coast",
                    kind: "path",
                    rect: { x: 120, y: 120, width: 300, height: 180 },
                  },
                  {
                    id: "beacon-a",
                    kind: "group",
                    rect: { x: 520, y: 240, width: 60, height: 60 },
                  },
                ],
              },
            },
          ],
        },
      ],
    };

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "cover",
          beats: [
            {
              id: "b1",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "draw",
                  target: target.svgElement("hero-svg", "coast"),
                  fillMode: "fade",
                  order: "parallel",
                  durationSec: 0.6,
                },
                {
                  effect: "reveal",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  from: "up",
                  delaySec: 0.4,
                  durationSec: 0.4,
                },
              ],
            },
            {
              id: "b2",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("title"), target.svgElement("hero-svg", "beacon-a")],
                  padding: 6,
                  radius: 4,
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  until: "sceneEnd",
                },
                {
                  effect: "zoom",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const video = { widthPx: 480, heightPx: 270, fps: 10 };
    const tl = solveVideoTimeline({ storyboard: sb, targets: svgTargets, video });

    // Frame 3 (t = 0.3s): coast mid-draw with fillMode="fade", order="parallel"; beacon-a still unentered (opacity=0)
    const u3 = tl.stateAt(3);
    expect(u3.type).toBe("frame");
    if (u3.type === "frame") {
      const coastOv = u3.state.overrides?.find(
        (o) => o.target.type === "svgElement" && o.target.elementId === "coast",
      );
      expect(coastOv?.strokeReveal?.fillMode).toBe("fade");
      expect(coastOv?.strokeReveal?.order).toBe("parallel");
      expect(coastOv?.strokeReveal?.progress).toBeGreaterThan(0);
      expect(coastOv?.strokeReveal?.progress).toBeLessThan(1);

      const beaconOv = u3.state.overrides?.find(
        (o) => o.target.type === "svgElement" && o.target.elementId === "beacon-a",
      );
      expect(beaconOv?.opacity).toBe(0);
    }

    // Frame 6 (t = 0.6s): coast finished drawing (stripped from overrides); beacon-a mid-reveal
    const u6 = tl.stateAt(6);
    expect(u6.type).toBe("frame");
    if (u6.type === "frame") {
      expect(
        u6.state.overrides?.find(
          (o) => o.target.type === "svgElement" && o.target.elementId === "coast",
        ),
      ).toBeUndefined();
      const beaconOv = u6.state.overrides?.find(
        (o) => o.target.type === "svgElement" && o.target.elementId === "beacon-a",
      );
      expect(beaconOv?.opacity).toBeGreaterThan(0);
      expect(beaconOv?.opacity).toBeLessThan(1);
      expect(beaconOv?.transform?.translateY).toBeGreaterThan(0);
    }

    // Frame 20 (t = 2.0s, settled in beat 2): spotlight cutouts include title + beacon-a, emphasisBox targets beacon-a, camera zoomed into beacon-a
    const u20 = tl.stateAt(20);
    expect(u20.type).toBe("frame");
    if (u20.type === "frame") {
      expect(u20.state.spotlight?.cutouts).toHaveLength(2);
      expect(
        u20.state.spotlight?.cutouts.some(
          (c) =>
            c.region.type === "target" &&
            c.region.target.type === "svgElement" &&
            c.region.target.elementId === "beacon-a",
        ),
      ).toBe(true);
      expect(u20.state.emphasisBoxes?.[0]?.region).toEqual({
        type: "target",
        target: { type: "svgElement", id: "hero-svg", elementId: "beacon-a" },
      });
      expect(u20.state.camera?.rect.width).toBeLessThan(960);
      expect(u20.state.camera?.rect.height).toBeLessThan(540);
    }
  });

  it("Scenario 1 & 2: solves pre-framed zoom (durationSec: 0) across transitions, mid-scene hard cuts, and immediate-release edge cases", () => {
    const camTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "intro",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "title",
              kind: "box",
              astPath: "title",
              rect: { x: 80, y: 180, width: 400, height: 120 },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "memo",
          size: { width: 612, height: 792 },
          nodes: [
            {
              id: "hero-band",
              kind: "box",
              astPath: "hero-band",
              rect: { x: 36, y: 36, width: 540, height: 180 },
            },
            {
              id: "lower-band",
              kind: "box",
              astPath: "lower-band",
              rect: { x: 36, y: 460, width: 540, height: 180 },
            },
          ],
          spans: [],
        },
      ],
    };

    const video16x9 = { widthPx: 1920, heightPx: 1080, fps: 10 } as const;

    // 1. Pre-framed entry on both `slide` and `fade` transitions into portrait page on 16:9 canvas
    for (const transition of [
      { type: "slide" as const, direction: "left" as const, durationSec: 0.3 },
      { type: "fade" as const, durationSec: 0.3 },
    ]) {
      const sb = storyboard({
        scenes: [
          scene({
            pageId: "intro",
            transition,
            beats: [{ id: "b0", durationSec: 0.5, pauseAfter: 0.4 }],
          }),
          scene({
            pageId: "memo",
            beats: [
              {
                id: "b1",
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("hero-band"),
                    paddingPt: 8,
                    delaySec: 0,
                    durationSec: 0,
                    until: "sceneEnd",
                  },
                ],
              },
            ],
          }),
        ],
      });
      const tl = solveVideoTimeline({ storyboard: sb, targets: camTargets, video: video16x9 });
      const sc0 = tl.scenes[0];
      const sc1 = tl.scenes[1];
      expect(sc0).toBeDefined();
      expect(sc1).toBeDefined();
      if (sc0 === undefined || sc1 === undefined) {
        return;
      }

      const trUnit = tl.stateAt(sc0.transitionStartFrame);
      const sc1Frame0 = tl.stateAt(sc1.startFrame);
      expect(trUnit.type).toBe("transition");
      expect(sc1Frame0.type).toBe("frame");
      if (trUnit.type === "transition" && sc1Frame0.type === "frame") {
        // transition.toState.camera matches Scene 1 frame 0's zoomed camera (NOT resting 1x)
        expect(trUnit.transition.toState?.camera).toBeDefined();
        expect(trUnit.transition.toState?.camera).toEqual(sc1Frame0.state.camera);
        // Zoomed full-bleed across 16:9 canvas (width <= 612, > 2.0x zoom over portrait rest scale)
        const cam = sc1Frame0.state.camera?.rect;
        expect(cam).toBeDefined();
        if (cam !== undefined) {
          expect(cam.x).toBeGreaterThanOrEqual(0);
          expect(cam.x + cam.width).toBeLessThanOrEqual(612 + 1e-5);
          const restScale = Math.min(1920 / 612, 1080 / 792);
          const effScale = Math.min(1920 / cam.width, 1080 / cam.height);
          expect(effScale / restScale).toBeGreaterThan(2.0);
        }
      }

      // All frames of Scene 1 coalesce into ONE static hold run
      const sc1Runs = tl.renderPlan.filter(
        (run) => run.unit.type === "frame" && run.unit.sceneIndex === 1,
      );
      expect(sc1Runs).toHaveLength(1);
      expect(sc1Runs[0]?.isStaticHold).toBe(true);
      expect(sc1Runs[0]?.repeatCount).toBe(sc1.endFrame - sc1.startFrame);
    }

    // 2a. Mid-scene hard camera cut (`durationSec: 0`) at Beat 1 & mid-beat `at`: zero interpolation frames
    const hardCutSb = storyboard({
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "cut-0",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "cut-1",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("lower-band"),
                  at: 0,
                  untilAt: 0.5,
                  durationSec: 0,
                },
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  at: 0.5,
                  durationSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const hardCutTl = solveVideoTimeline({
      storyboard: hardCutSb,
      targets: camTargets,
      video: video16x9,
    });
    // 3 exact static holds: [0..9] hero-band, [10..14] lower-band, [15..19] hero-band (zero transition frames!)
    expect(hardCutTl.renderPlan).toHaveLength(3);
    expect(hardCutTl.renderPlan.map((r) => r.repeatCount)).toEqual([10, 5, 5]);
    const uBeforeCut = hardCutTl.stateAt(9);
    const uAtCut1 = hardCutTl.stateAt(10);
    const uAtCut2 = hardCutTl.stateAt(15);
    if (uBeforeCut.type === "frame" && uAtCut1.type === "frame" && uAtCut2.type === "frame") {
      expect(uAtCut1.state.camera?.rect.y).toBeGreaterThan(
        (uBeforeCut.state.camera?.rect.y ?? 0) + 200,
      );
      expect(uAtCut2.state.camera).toEqual(uBeforeCut.state.camera);
    }

    // 2b. Short final beat where `durationSec: 0` release begins immediately at tStart (`targetPose !== restPose`):
    //     snaps to `targetPose` at tStart and smoothly interpolates back to `restPose` over [tStart, relEnd].
    const shortReleaseSb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "short-final",
              durationSec: 0.3, // < releaseDurationSec (0.4), so effRelStart === tStart (0)
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
          ],
        }),
      ],
    });
    const shortReleaseTl = solveVideoTimeline({
      storyboard: shortReleaseSb,
      targets: camTargets,
      video: { widthPx: 960, heightPx: 540, fps: 20 },
    });
    const sr0 = shortReleaseTl.stateAt(0); // t = 0.00 -> targetPose
    const sr3 = shortReleaseTl.stateAt(3); // t = 0.15 -> midpoint between targetPose and restPose
    const sr5 = shortReleaseTl.stateAt(5); // t = 0.25 -> closer to restPose than midpoint
    expect(sr0.type).toBe("frame");
    expect(sr3.type).toBe("frame");
    expect(sr5.type).toBe("frame");
    if (sr0.type === "frame" && sr3.type === "frame" && sr5.type === "frame") {
      expect(sr0.state.camera).toBeDefined();
      expect(sr3.state.camera).toBeDefined();
      expect(sr5.state.camera).toBeDefined();
      expect(sr3.state.camera?.rect.height ?? 0).toBeGreaterThan(
        sr0.state.camera?.rect.height ?? 0,
      );
      expect(sr5.state.camera?.rect.height ?? 0).toBeGreaterThan(
        sr3.state.camera?.rect.height ?? 0,
      );
      expect(sr5.state.camera?.rect.height ?? 9999).toBeLessThan(792);
    }

    // 2c. Zoomed Beat 0 hard-cutting back to full-page resting view (`targetPose === restPose`)
    //     on a short final beat (`effRelStart === tStart`): must snap to resting view, NOT stay zoomed!
    const cutToRestSb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "memo",
          beats: [
            {
              id: "zoomed-0",
              durationSec: 0.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  durationSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
            {
              id: "cut-rest-short",
              durationSec: 0.2, // < releaseDurationSec (0.4) -> effRelStart === tStart (0.5)
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  rect: { x: 0, y: 0, width: 612, height: 792 },
                  paddingPt: 0,
                  durationSec: 0,
                  until: "nextBeat",
                },
              ],
            },
          ],
        }),
      ],
    });
    const cutToRestTl = solveVideoTimeline({
      storyboard: cutToRestSb,
      targets: camTargets,
      video: video16x9,
    });
    const uZoomed = cutToRestTl.stateAt(4); // t = 0.4s: zoomed on hero-band
    const uRest = cutToRestTl.stateAt(5); // t = 0.5s: hard cut back to resting full-page view
    expect(uZoomed.type).toBe("frame");
    expect(uRest.type).toBe("frame");
    if (uZoomed.type === "frame" && uRest.type === "frame") {
      expect(uZoomed.state.camera).toBeDefined();
      expect(uRest.state.camera).toBeUndefined();
      expect(uRest.state).toEqual({});
    }
  });

  it("Scenario 5: guarantees single-target parity, default staggers, heterogeneous draw.targets[], and multi-chart revealChart.targets[]", () => {
    const multiTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "k1", kind: "box", astPath: "k1", rect: { x: 0, y: 0, width: 100, height: 60 } },
            {
              id: "k2",
              kind: "box",
              astPath: "k2",
              rect: { x: 120, y: 0, width: 100, height: 60 },
            },
            {
              id: "k3",
              kind: "box",
              astPath: "k3",
              rect: { x: 240, y: 0, width: 100, height: 60 },
            },
            {
              id: "rule-1",
              kind: "rule",
              astPath: "rule-1",
              rect: { x: 0, y: 80, width: 300, height: 2 },
            },
            {
              id: "art",
              kind: "image",
              astPath: "art",
              rect: { x: 0, y: 100, width: 120, height: 120 },
              detail: {
                type: "image",
                format: "svg",
                svgElements: [
                  { id: "ring", kind: "path", rect: { x: 10, y: 110, width: 80, height: 80 } },
                ],
              },
            },
            {
              id: "tbl",
              kind: "table",
              astPath: "tbl",
              rect: { x: 0, y: 240, width: 300, height: 100 },
              detail: {
                type: "table",
                headerRows: [
                  {
                    index: 0,
                    firstCellText: "H",
                    rect: { x: 0, y: 240, width: 300, height: 20 },
                    cells: [],
                  },
                ],
                bodyRows: [
                  {
                    index: 0,
                    kind: "data",
                    firstCellText: "R0",
                    rect: { x: 0, y: 260, width: 300, height: 20 },
                    cells: [],
                  },
                  {
                    index: 1,
                    kind: "data",
                    firstCellText: "R1",
                    rect: { x: 0, y: 280, width: 300, height: 20 },
                    cells: [],
                  },
                ],
                columns: [
                  { index: 0, headerText: "H", rect: { x: 0, y: 240, width: 300, height: 100 } },
                ],
              },
            },
            {
              id: "lst",
              kind: "list",
              astPath: "lst",
              rect: { x: 0, y: 360, width: 300, height: 80 },
              detail: {
                type: "list",
                items: [
                  {
                    index: 0,
                    depth: 0,
                    text: "Item 0",
                    rect: { x: 0, y: 360, width: 300, height: 24 },
                  },
                  {
                    index: 1,
                    depth: 0,
                    text: "Item 1",
                    rect: { x: 0, y: 384, width: 300, height: 24 },
                  },
                ],
              },
            },
            {
              id: "diag",
              kind: "diagram",
              astPath: "diag",
              rect: { x: 400, y: 0, width: 300, height: 150 },
              detail: {
                type: "diagram",
                anchors: [
                  { name: "a", rect: { x: 410, y: 20, width: 60, height: 30 } },
                  { name: "b", rect: { x: 560, y: 20, width: 60, height: 30 } },
                ],
                connectors: [
                  {
                    index: 0,
                    kind: "edge",
                    fromAnchor: "a",
                    toAnchor: "b",
                    labels: [
                      {
                        index: 0,
                        elementId: "diag-lbl",
                        rect: { x: 480, y: 10, width: 40, height: 14 },
                      },
                    ],
                  },
                ],
              },
            },
            {
              id: "diag-lbl",
              kind: "text",
              astPath: "diag-lbl",
              rect: { x: 480, y: 10, width: 40, height: 14 },
            },
            {
              id: "bars",
              kind: "chart",
              astPath: "bars",
              rect: { x: 400, y: 180, width: 240, height: 150 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1", "Q2"],
                series: [],
                marks: [{ markIndex: 0, kind: "callout", label: "Peak" }],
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
                    target: { kind: "mark", markIndex: 0 },
                    label: "Peak",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "stacked",
              kind: "chart",
              astPath: "stacked",
              rect: { x: 660, y: 180, width: 240, height: 150 },
              detail: {
                type: "chart",
                preset: "stackedTimelineBars",
                categories: ["Q1"],
                series: ["A", "B"],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Target" }],
                targets: [
                  {
                    target: { kind: "stackCategory", categoryIndex: 0 },
                    label: "Q1",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 0 },
                    label: "A",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 1 },
                    label: "B",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "mark", markIndex: 0 },
                    label: "Target",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "stacked4",
              kind: "chart",
              astPath: "stacked4",
              rect: { x: 660, y: 340, width: 240, height: 150 },
              detail: {
                type: "chart",
                preset: "stackedTimelineBars",
                categories: ["Q1"],
                series: ["S0", "S1", "S2", "S3"],
                marks: [],
                targets: [
                  {
                    target: { kind: "stackCategory", categoryIndex: 0 },
                    label: "Q1",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 0 },
                    label: "S0",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 1 },
                    label: "S1",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 2 },
                    label: "S2",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 3 },
                    label: "S3",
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
              rect: { x: 400, y: 340, width: 240, height: 150 },
              detail: {
                type: "chart",
                preset: "multiScenarioLines",
                categories: ["2025", "2026"],
                series: ["Base", "Bull", "Bear"],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Bench" }],
                targets: [
                  {
                    target: { kind: "series", seriesIndex: 0 },
                    label: "Base",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 1 },
                    label: "Bull",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "series", seriesIndex: 2 },
                    label: "Bear",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "mark", markIndex: 0 },
                    label: "Bench",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Exact bit-for-bit parity between { target: X } and { targets: [X] } for all 4 entrance actions
    const parityCases: readonly (readonly [ActionSpec, ActionSpec])[] = [
      [
        { effect: "reveal", target: target.node("k1"), from: "up", durationSec: 0.4 },
        { effect: "reveal", targets: [target.node("k1")], from: "up", durationSec: 0.4 },
      ],
      [
        { effect: "revealRows", target: target.node("tbl"), includeHeader: true, durationSec: 0.3 },
        {
          effect: "revealRows",
          targets: [target.node("tbl")],
          includeHeader: true,
          durationSec: 0.3,
        },
      ],
      [
        {
          effect: "revealChart",
          target: target.node("stacked"),
          order: "series",
          durationSec: 0.4,
        },
        {
          effect: "revealChart",
          targets: [target.node("stacked")],
          order: "series",
          durationSec: 0.4,
        },
      ],
      [
        { effect: "draw", target: target.node("diag"), durationSec: 0.4 },
        { effect: "draw", targets: [target.node("diag")], durationSec: 0.4 },
      ],
    ];
    for (const [singleAct, multiAct] of parityCases) {
      const tlSingle = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [{ durationSec: 1.0, pauseAfter: 0, actions: [singleAct] }],
            }),
          ],
        }),
        targets: multiTargets,
        video: fps20,
      });
      const tlMulti = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [{ durationSec: 1.0, pauseAfter: 0, actions: [multiAct] }],
            }),
          ],
        }),
        targets: multiTargets,
        video: fps20,
      });
      expect(tlMulti.renderPlan, singleAct.effect).toEqual(tlSingle.renderPlan);
    }

    // 2. reveal default staggerSec = 0 (parallel) vs explicit staggerSec = 0.2 (cascade)
    const revParallel = solveVideoTimeline({
      storyboard: storyboard({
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
                    targets: [target.node("k1"), target.node("k2"), target.node("k3")],
                    durationSec: 0.4,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps20,
    });
    const rpMid = revParallel.stateAt(4); // t = 0.2s: all 3 cards have identical opacity & translateY
    if (rpMid.type === "frame") {
      const byId = new Map((rpMid.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const o1 = byId.get(frameTargetKey({ type: "node", id: "k1" }));
      const o2 = byId.get(frameTargetKey({ type: "node", id: "k2" }));
      const o3 = byId.get(frameTargetKey({ type: "node", id: "k3" }));
      expect(o1?.opacity).toBeGreaterThan(0);
      expect(o2?.opacity).toBe(o1?.opacity);
      expect(o3?.opacity).toBe(o1?.opacity);
    }

    const revCascade = solveVideoTimeline({
      storyboard: storyboard({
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
                    targets: [target.node("k1"), target.node("k2"), target.node("k3")],
                    staggerSec: 0.2,
                    durationSec: 0.4,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps20,
    });
    const rcAt015 = revCascade.stateAt(3); // t = 0.15s: k1 animating, k2 & k3 still hidden (0)
    const rcAt025 = revCascade.stateAt(5); // t = 0.25s: k1 & k2 animating, k3 still hidden (0)
    if (rcAt015.type === "frame" && rcAt025.type === "frame") {
      const m15 = new Map(
        (rcAt015.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      const m25 = new Map(
        (rcAt025.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(m15.get(frameTargetKey({ type: "node", id: "k1" }))?.opacity).toBeGreaterThan(0);
      expect(m15.get(frameTargetKey({ type: "node", id: "k2" }))?.opacity).toBe(0);
      expect(m15.get(frameTargetKey({ type: "node", id: "k3" }))?.opacity).toBe(0);
      expect(m25.get(frameTargetKey({ type: "node", id: "k2" }))?.opacity).toBeGreaterThan(0);
      expect(m25.get(frameTargetKey({ type: "node", id: "k3" }))?.opacity).toBe(0);
    }

    // 3. Heterogeneous draw.targets[] (rule + svgElement + callout mark + diagram connector w/ auto-label)
    const heteroDrawTl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.5,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "draw",
                    targets: [
                      target.node("rule-1"),
                      target.svgElement("art", "ring"),
                      target.mark("bars", { kind: "callout", index: 0 }),
                      target.diagramConnector("diag", 0),
                    ],
                    durationSec: 0.4,
                    // default staggerSec = 0.1 -> slots 0 (0.0), 1 (0.1), 2 (0.2), 3 (0.3)
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps20,
    });
    const hdAt035 = heteroDrawTl.stateAt(7); // t = 0.35s: all 4 items mid-stroke
    if (hdAt035.type === "frame") {
      const m = new Map((hdAt035.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "node", id: "rule-1" }))?.strokeReveal?.progress,
      ).toBeGreaterThan(0);
      expect(
        m.get(frameTargetKey({ type: "svgElement", id: "art", elementId: "ring" }))?.strokeReveal
          ?.progress,
      ).toBeGreaterThan(0);
      // Callout mark uses `leader` strokeReveal (per-item chartMarkKind)
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "bars",
            target: { kind: "mark", markIndex: 0 },
            part: "leader",
          }),
        )?.strokeReveal?.progress,
      ).toBeGreaterThan(0);
      expect(
        m.get(frameTargetKey({ type: "diagramConnector", id: "diag", index: 0 }))?.strokeReveal
          ?.progress,
      ).toBeGreaterThan(0);
      // Auto connector label starts at slot 3 (t=0.3s) and stays 0 until lateFade [0.85, 1.0] -> u=(0.05/0.4)=0.125 -> 0
      expect(m.get(frameTargetKey({ type: "node", id: "diag-lbl" }))?.opacity).toBe(0);
    }

    // 3b. Multi-element revealRows.targets[] uses default 0.06s sequential stagger across rows & list items
    const fps50 = { widthPx: 960, heightPx: 540, fps: 50 } as const;
    const multiRowsTl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "revealRows",
                    targets: [
                      target.tableBodyRow("tbl", 0),
                      target.tableBodyRow("tbl", 1),
                      target.listItem("lst", 0),
                    ],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps50,
    });
    const row0Key = frameTargetKey({ type: "tableBodyRow", id: "tbl", index: 0 });
    const row1Key = frameTargetKey({ type: "tableBodyRow", id: "tbl", index: 1 });
    const list0Key = frameTargetKey({ type: "listItem", id: "lst", index: 0 });
    const mrAt004 = multiRowsTl.stateAt(2); // t = 0.04s: row 0 animating, row 1 (0.06s) & list 0 (0.12s) hidden
    const mrAt008 = multiRowsTl.stateAt(4); // t = 0.08s: row 0 & row 1 animating, list 0 still hidden
    const mrAt014 = multiRowsTl.stateAt(7); // t = 0.14s: list 0 animating
    if (mrAt004.type === "frame" && mrAt008.type === "frame" && mrAt014.type === "frame") {
      const m04 = new Map(
        (mrAt004.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      const m08 = new Map(
        (mrAt008.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      const m14 = new Map(
        (mrAt014.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(m04.get(row0Key)?.opacity).toBeGreaterThan(0);
      expect(m04.get(row0Key)?.opacity).toBeLessThan(1);
      expect(m04.get(row0Key)?.transform?.translateY).toBeGreaterThan(0);
      expect(m04.get(row1Key)?.opacity).toBe(0);
      expect(m04.get(list0Key)?.opacity).toBe(0);

      expect(m08.get(row1Key)?.opacity).toBeGreaterThan(0);
      expect(m08.get(row1Key)?.opacity).toBeLessThan(m08.get(row0Key)?.opacity ?? 0);
      expect(m08.get(list0Key)?.opacity).toBe(0);

      expect(m14.get(list0Key)?.opacity).toBeGreaterThan(0);
      expect(m14.get(list0Key)?.opacity).toBeLessThan(1);
    }

    // 4a. Heterogeneous multi-chart revealChart.targets[] with omitted durationSec/staggerSec:
    //     bars (timelineBars: dur=0.40, stag=0.06, 2 cats -> end=0.46, autoMark fade [0.30, 0.46])
    //     lines (multiScenarioLines: start=0.06, dur=0.55, stag=0.10, 3 series -> end=0.81, autoMark fade [0.59, 0.81])
    const heteroChartTl = solveVideoTimeline({
      storyboard: storyboard({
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
                    targets: [target.node("bars"), target.node("lines")],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps50,
    });
    const barsBar0ShapeKey = frameTargetKey({
      type: "chart",
      id: "bars",
      target: { kind: "bar", categoryIndex: 0 },
      part: "shape",
    });
    const linesSer0Key = frameTargetKey({
      type: "chart",
      id: "lines",
      target: { kind: "series", seriesIndex: 0 },
    });
    const linesSer0StrokeKey = frameTargetKey({
      type: "chart",
      id: "lines",
      target: { kind: "series", seriesIndex: 0 },
      part: "stroke",
    });
    const barsMarkKey = frameTargetKey({
      type: "chart",
      id: "bars",
      target: { kind: "mark", markIndex: 0 },
    });
    const linesMarkKey = frameTargetKey({
      type: "chart",
      id: "lines",
      target: { kind: "mark", markIndex: 0 },
    });
    const hc004 = heteroChartTl.stateAt(2); // t = 0.04s: bars bar 0 animating, lines ser 0 hidden (< 0.06s targetStagger)
    const hc010 = heteroChartTl.stateAt(5); // t = 0.10s: bars uses scaleY, lines uses strokeReveal
    const hc038 = heteroChartTl.stateAt(19); // t = 0.38s: bars autoMark mid-fade [0.30, 0.46], lines autoMark still 0
    const hc050 = heteroChartTl.stateAt(25); // t = 0.50s: bars autoMark settled, lines autoMark still 0 (< 0.59s)
    const hc070 = heteroChartTl.stateAt(35); // t = 0.70s: bars autoMark settled, lines autoMark mid-fade [0.59, 0.81]
    if (
      hc004.type === "frame" &&
      hc010.type === "frame" &&
      hc038.type === "frame" &&
      hc050.type === "frame" &&
      hc070.type === "frame"
    ) {
      const m04 = new Map((hc004.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m10 = new Map((hc010.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m38 = new Map((hc038.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m50 = new Map((hc050.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m70 = new Map((hc070.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));

      expect(m04.get(barsBar0ShapeKey)?.transform?.scaleY).toBeGreaterThan(0);
      expect(m04.get(linesSer0Key)?.opacity).toBe(0);

      expect(m10.get(barsBar0ShapeKey)?.transform?.scaleY).toBeGreaterThan(0);
      expect(m10.get(linesSer0StrokeKey)?.strokeReveal?.progress).toBeGreaterThan(0);

      // Disjoint per-chart autoChartMarks windows (would fail if global maxEndSec/itemDurationSec were used)
      expect(m38.get(barsMarkKey)?.opacity).toBeCloseTo(0.5, 4);
      expect(m38.get(linesMarkKey)?.opacity).toBe(0);
      expect(m50.get(barsMarkKey)).toBeUndefined();
      expect(m50.get(linesMarkKey)?.opacity).toBe(0);
      expect(m70.get(barsMarkKey)).toBeUndefined();
      expect(m70.get(linesMarkKey)?.opacity).toBeCloseTo(0.5, 4);
    }

    // 4b. Multi-chart stackedTimelineBars (order: "series") with distinct series counts (2 vs 4)
    //     falsifiably exercises independent per-chart stackedCategoryOwners late-fade windows:
    //     stacked  (2 series): targetStart=0.00, final series [0.10, 0.50] -> stackCategory label fades [0.34, 0.50]
    //     stacked4 (4 series): targetStart=0.10, final series [0.40, 0.80] -> stackCategory label fades [0.64, 0.80]
    const multiStackedTl = solveVideoTimeline({
      storyboard: storyboard({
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
                    targets: [target.node("stacked"), target.node("stacked4")],
                    order: "series",
                    staggerSec: 0.1,
                    durationSec: 0.4,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: multiTargets,
      video: fps50,
    });
    const stkCatLblKey = frameTargetKey({
      type: "chart",
      id: "stacked",
      target: { kind: "stackCategory", categoryIndex: 0 },
      part: "label",
    });
    const stk4CatLblKey = frameTargetKey({
      type: "chart",
      id: "stacked4",
      target: { kind: "stackCategory", categoryIndex: 0 },
      part: "label",
    });
    const ms042 = multiStackedTl.stateAt(21); // t = 0.42s: stacked mid-fade, stacked4 hidden
    const ms054 = multiStackedTl.stateAt(27); // t = 0.54s: stacked settled, stacked4 still hidden
    const ms072 = multiStackedTl.stateAt(36); // t = 0.72s: stacked settled, stacked4 mid-fade
    if (ms042.type === "frame" && ms054.type === "frame" && ms072.type === "frame") {
      const m42 = new Map((ms042.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m54 = new Map((ms054.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const m72 = new Map((ms072.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m42.get(stkCatLblKey)?.opacity).toBeGreaterThan(0);
      expect(m42.get(stkCatLblKey)?.opacity).toBeLessThan(1);
      expect(m42.get(stk4CatLblKey)?.opacity).toBe(0);
      expect(m54.get(stkCatLblKey)).toBeUndefined();
      expect(m54.get(stk4CatLblKey)?.opacity).toBe(0);
      expect(m72.get(stkCatLblKey)).toBeUndefined();
      expect(m72.get(stk4CatLblKey)?.opacity).toBeGreaterThan(0);
      expect(m72.get(stk4CatLblKey)?.opacity).toBeLessThan(1);
    }
  });

  it("Scenario 6 & 7: animates sankeyPath hops decoupled from staggerSec, DAG-frontier anchor skipping, reveal on sankeyPath, and deduplicated highlight spotlights", () => {
    const skTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "sk",
              kind: "chart",
              astPath: "sk",
              rect: { x: 40, y: 40, width: 880, height: 420 },
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, label: "Input", nodeIds: ["rev", "alt"] },
                  { stageIndex: 1, label: "Gross", nodeIds: ["gp"] },
                  { stageIndex: 2, label: "Op", nodeIds: ["ebitda", "rd", "sga"] },
                  { stageIndex: 3, label: "Cash", nodeIds: ["fcf", "tax"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyNode", nodeId: "rev" },
                    label: "Rev",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "alt" },
                    label: "Alt",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "GP",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "ebitda" },
                    label: "EBITDA",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rd" },
                    label: "R&D",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "sga" },
                    label: "SG&A",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "fcf" },
                    label: "FCF",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "tax" },
                    label: "Tax",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "alt", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "alt", targetId: "ebitda" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "ebitda" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "rd" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "sga" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "ebitda", targetId: "fcf" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "ebitda", targetId: "tax" },
                    hasShape: true,
                    hasLabel: false,
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    const nodeKey = sankeyNodeKey;
    const linkKey = sankeyLinkKey;

    // 1. Multi-beat branching & merging DAG with staggerSec: 0 concurrent branch fan-out + highlight beat
    const dagSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              // Beat 0 [0.0, 2.5]: 7 hops * 0.3s = 2.1s
              durationSec: 2.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["rev", "gp", "ebitda", "fcf"]),
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 1 [2.5, 3.5]: concurrent branches (`staggerSec: 0`) skipping `gp` with zero dead delay
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  targets: [
                    target.sankeyPath("sk", ["gp", "rd"]),
                    target.sankeyPath("sk", ["gp", "sga"]),
                  ],
                  staggerSec: 0,
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 2 [3.5, 5.0]: interior-anchor merge skipping `ebitda` -> 4 hops * 0.3s = 1.2s
              durationSec: 1.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["alt", "ebitda", "tax"]),
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 3 [5.0, 5.5]: bridge link skipping both `alt` and `gp` -> 1 hop [5.0, 5.3]
              durationSec: 0.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["alt", "gp"]),
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 4 [5.5, 6.5]: branching highlight sharing prefix `["rev", "gp"]` + member node `gp`
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.sankeyPath("sk", ["rev", "gp", "rd"]),
                    target.sankeyPath("sk", ["rev", "gp", "sga"]),
                    target.sankeyNode("sk", "gp"),
                  ],
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const dagTl = solveVideoTimeline({ storyboard: dagSb, targets: skTargets, video: fps20 });

    // Beat 0: t=0.15s -> rev animating (scaleY + lateFade), rev->gp hidden (0)
    const f015 = dagTl.stateAt(3);
    // Beat 0: t=0.45s -> rev settled, rev->gp wiping (0 < progress < 1), gp still hidden (0)
    const f045 = dagTl.stateAt(9);
    // Beat 1: t=2.65s (0.15s into beat 1) -> gp steady (not overridden), BOTH gp->rd and gp->sga wiping!
    const f265 = dagTl.stateAt(53);
    // Beat 1: t=2.95s -> gp->rd & gp->sga settled, BOTH rd & sga animating!
    const f295 = dagTl.stateAt(59);
    // Beat 2: t=4.25s (0.75s into beat 2: alt [3.5..3.8], alt->ebitda [3.8..4.1], ebitda skipped, ebitda->tax [4.1..4.4])
    const f425 = dagTl.stateAt(85);
    // Beat 3: t=5.15s -> alt & gp steady, bridge link alt->gp wiping!
    const f515 = dagTl.stateAt(103);
    // Beat 4: t=6.0s -> spotlight settled at dimOpacity 0.25, chrome untouched, highlighted paths at 1.0
    const f600 = dagTl.stateAt(120);

    if (
      f015.type === "frame" &&
      f045.type === "frame" &&
      f265.type === "frame" &&
      f295.type === "frame" &&
      f425.type === "frame" &&
      f515.type === "frame" &&
      f600.type === "frame"
    ) {
      const m015 = new Map((f015.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m015.get(nodeKey("rev", "shape"))?.transform?.scaleY).toBeGreaterThan(0);
      expect(m015.get(nodeKey("rev", "label"))?.opacity).toBe(0);
      expect(m015.get(linkKey("rev", "gp"))?.opacity).toBe(0);

      const m045 = new Map((f045.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m045.get(nodeKey("rev", "shape"))).toBeUndefined();
      expect(m045.get(linkKey("rev", "gp", "shape"))?.wipe?.progress).toBeGreaterThan(0);
      expect(m045.get(linkKey("rev", "gp", "shape"))?.wipe?.progress).toBeLessThan(1);
      expect(m045.get(nodeKey("gp"))?.opacity).toBe(0);

      // Beat 1: zero dead delay on skipped `gp`, full durationSec link wipes even with staggerSec: 0!
      const m265 = new Map((f265.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m265.get(nodeKey("gp"))).toBeUndefined();
      expect(m265.get(nodeKey("gp", "shape"))).toBeUndefined();
      expect(m265.get(linkKey("gp", "rd", "shape"))?.wipe?.progress).toBeCloseTo(0.5, 4);
      expect(m265.get(linkKey("gp", "sga", "shape"))?.wipe?.progress).toBeCloseTo(0.5, 4);
      expect(m265.get(nodeKey("rd"))?.opacity).toBe(0);
      expect(m265.get(nodeKey("sga"))?.opacity).toBe(0);

      const m295 = new Map((f295.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m295.get(linkKey("gp", "rd", "shape"))).toBeUndefined();
      expect(m295.get(nodeKey("rd", "shape"))?.transform?.scaleY).toBeGreaterThan(0);
      expect(m295.get(nodeKey("sga", "shape"))?.transform?.scaleY).toBeGreaterThan(0);

      // Beat 2: interior anchor `ebitda` skipped with zero dead delay -> `ebitda->tax` wipes at [4.1..4.4]
      const m425 = new Map((f425.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m425.get(nodeKey("ebitda"))).toBeUndefined();
      expect(m425.get(nodeKey("ebitda", "shape"))).toBeUndefined();
      expect(m425.get(linkKey("ebitda", "tax", "shape"))?.wipe?.progress).toBeCloseTo(0.5, 4);

      // Beat 3: bridge link wipes immediately at [5.0..5.3]
      const m515 = new Map((f515.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m515.get(nodeKey("alt"))).toBeUndefined();
      expect(m515.get(nodeKey("gp"))).toBeUndefined();
      expect(m515.get(linkKey("alt", "gp", "shape"))?.wipe?.progress).toBeCloseTo(0.5, 4);

      // Beat 4: spotlight keeps all highlighted path members at 1.0, dims peer data to 0.25, keeps chrome untouched
      const m600 = new Map((f600.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m600.get(frameTargetKey({ type: "chartRole", id: "sk", role: "data" }))?.opacity).toBe(
        0.25,
      );
      expect(
        m600.get(frameTargetKey({ type: "chartRole", id: "sk", role: "chrome" })),
      ).toBeUndefined();
      for (const expectedFull of [
        nodeKey("rev"),
        linkKey("rev", "gp"),
        nodeKey("gp"),
        linkKey("gp", "rd"),
        nodeKey("rd"),
        linkKey("gp", "sga"),
        nodeKey("sga"),
      ]) {
        expect(m600.get(expectedFull)?.opacity, expectedFull).toBe(1);
      }
      // Peer nodes/links inherit 0.25 without explicit 1.0 override
      expect(m600.get(nodeKey("ebitda"))).toBeUndefined();
      expect(m600.get(linkKey("gp", "ebitda"))).toBeUndefined();
    }

    // 2. Branching `staggerSec: 0.2` offsets branch 1 by 0.2s while still keeping full 0.3s wipes
    const staggeredBranchTl = solveVideoTimeline({
      storyboard: storyboard({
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
                    target: target.sankeyNode("sk", "gp"),
                    durationSec: 0.3,
                  },
                ],
              },
              {
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "revealChart",
                    targets: [
                      target.sankeyPath("sk", ["gp", "rd"]),
                      target.sankeyPath("sk", ["gp", "sga"]),
                    ],
                    staggerSec: 0.2,
                    durationSec: 0.3,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: skTargets,
      video: fps20,
    });
    const sbAt110 = staggeredBranchTl.stateAt(22); // t = 1.10s: gp->rd wiping, gp->sga still hidden (starts 1.2s)
    const sbAt135 = staggeredBranchTl.stateAt(27); // t = 1.35s: gp->rd settled, gp->sga at midpoint (0.15/0.3 = 0.5)
    if (sbAt110.type === "frame" && sbAt135.type === "frame") {
      const m110 = new Map(
        (sbAt110.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      const m135 = new Map(
        (sbAt135.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      expect(m110.get(linkKey("gp", "rd", "shape"))?.wipe?.progress).toBeGreaterThan(0);
      expect(m110.get(linkKey("gp", "sga"))?.opacity).toBe(0);
      expect(m135.get(linkKey("gp", "rd", "shape"))).toBeUndefined();
      expect(m135.get(linkKey("gp", "sga", "shape"))?.wipe?.progress).toBeCloseTo(0.5, 4);
    }

    // 3. `reveal` on `sankeyPath` fades & translates all unentered members together as one unit while skipping anchor
    const revealPathTl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                durationSec: 0.5,
                pauseAfter: 0,
                actions: [
                  { effect: "reveal", target: target.sankeyNode("sk", "gp"), durationSec: 0.3 },
                ],
              },
              {
                durationSec: 0.5,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    target: target.sankeyPath("sk", ["gp", "rd"]),
                    from: "up",
                    durationSec: 0.4,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: skTargets,
      video: fps20,
    });
    const rpAt070 = revealPathTl.stateAt(14); // t = 0.70s (midpoint of [0.5, 0.9]): gp steady, gp->rd & rd move together
    if (rpAt070.type === "frame") {
      const m = new Map((rpAt070.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m.get(nodeKey("gp"))).toBeUndefined();
      const lOv = m.get(linkKey("gp", "rd"));
      const nOv = m.get(nodeKey("rd"));
      expect(lOv?.opacity).toBeGreaterThan(0);
      expect(lOv?.opacity).toBeLessThan(1);
      expect(nOv?.opacity).toBe(lOv?.opacity);
      expect(lOv?.transform?.translateY).toBeGreaterThan(0);
      expect(nOv?.transform?.translateY).toBe(lOv?.transform?.translateY);
    }
  });
});

interface CameraScreenSample {
  readonly effScale: number;
  readonly viewX: number;
  readonly viewY: number;
  readonly vw: number;
  readonly vh: number;
}

function decodeCameraSample(
  rect:
    | {
        readonly x: number;
        readonly y: number;
        readonly width: number;
        readonly height: number;
      }
    | undefined,
  pageW: number,
  pageH: number,
  vpW: number,
  vpH: number,
): CameraScreenSample {
  const scaleX = vpW / pageW;
  const scaleY = vpH / pageH;
  const restScale = Math.min(scaleX, scaleY);
  const vwRest = scaleX <= scaleY ? pageW : vpW / restScale;
  const vhRest = scaleY <= scaleX ? pageH : vpH / restScale;
  const restX0 = scaleX <= scaleY ? 0 : (pageW - vwRest) * 0.5;
  const restY0 = scaleY <= scaleX ? 0 : (pageH - vhRest) * 0.5;
  if (rect === undefined) {
    return { effScale: restScale, viewX: restX0, viewY: restY0, vw: vwRest, vh: vhRest };
  }
  const effScale = Math.min(vpW / rect.width, vpH / rect.height);
  const vw = vpW / effScale;
  const vh = vpH / effScale;
  const cx = rect.x + rect.width * 0.5;
  const cy = rect.y + rect.height * 0.5;
  const restX1 = pageW - restX0;
  const restY1 = pageH - restY0;
  const viewX = Math.min(Math.max(restX0, cx - vw * 0.5), Math.max(restX0, restX1 - vw));
  const viewY = Math.min(Math.max(restY0, cy - vh * 0.5), Math.max(restY0, restY1 - vh));
  return { effScale, viewX, viewY, vw, vh };
}

function assertStraightAndMonotonic(
  samples: readonly CameraScreenSample[],
  points: readonly (readonly [number, number])[],
  pageW: number,
  pageH: number,
  label: string,
): void {
  const s0 = samples[0];
  const s1 = samples.at(-1);
  expect(s0, `${label}: missing start sample`).toBeDefined();
  expect(s1, `${label}: missing end sample`).toBeDefined();
  if (s0 === undefined || s1 === undefined) return;

  for (const [px, py] of points) {
    const sx0 = (px - s0.viewX) * s0.effScale;
    const sy0 = (py - s0.viewY) * s0.effScale;
    const sx1 = (px - s1.viewX) * s1.effScale;
    const sy1 = (py - s1.viewY) * s1.effScale;
    const dx = sx1 - sx0;
    const dy = sy1 - sy0;
    const len = Math.hypot(dx, dy);
    const minX = Math.min(sx0, sx1);
    const maxX = Math.max(sx0, sx1);
    const minY = Math.min(sy0, sy1);
    const maxY = Math.max(sy0, sy1);

    for (const sm of samples) {
      const sx = (px - sm.viewX) * sm.effScale;
      const sy = (py - sm.viewY) * sm.effScale;
      expect(sx, `${label} (${px},${py}) x overshoot`).toBeGreaterThanOrEqual(minX - 1e-4);
      expect(sx, `${label} (${px},${py}) x overshoot`).toBeLessThanOrEqual(maxX + 1e-4);
      expect(sy, `${label} (${px},${py}) y overshoot`).toBeGreaterThanOrEqual(minY - 1e-4);
      expect(sy, `${label} (${px},${py}) y overshoot`).toBeLessThanOrEqual(maxY + 1e-4);
      if (len > 1e-6) {
        const perpDev = Math.abs((sx - sx0) * dy - (sy - sy0) * dx) / len;
        expect(perpDev, `${label} (${px},${py}) straight-line deviation`).toBeLessThan(1e-4);
      }
    }
  }

  // Page edges [0, pageW] x [0, pageH] must intersect every sample.
  for (const sm of samples) {
    expect(sm.viewX).toBeLessThan(pageW);
    expect(sm.viewX + sm.vw).toBeGreaterThan(0);
    expect(sm.viewY).toBeLessThan(pageH);
    expect(sm.viewY + sm.vh).toBeGreaterThan(0);
  }
}

function sankeyNodeKey(nodeId: string, part?: ChartPart): string {
  return frameTargetKey(
    part !== undefined
      ? { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId }, part }
      : { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId } },
  );
}

function sankeyLinkKey(sourceId: string, targetId: string, part?: ChartPart): string {
  return frameTargetKey(
    part !== undefined
      ? { type: "chart", id: "sk", target: { kind: "sankeyLink", sourceId, targetId }, part }
      : { type: "chart", id: "sk", target: { kind: "sankeyLink", sourceId, targetId } },
  );
}
