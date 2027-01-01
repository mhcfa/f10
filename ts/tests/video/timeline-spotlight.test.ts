import { describe, expect, it } from "vitest";

import type { ChartTarget, ChartTargets, DocumentTargets } from "../../src/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
import { easeInOutCubic, easeOutCubic, lateFade, lerp } from "../../src/video/easing.js";
import { chartTargetKey, frameTargetKey } from "../../src/video/resolver/index.js";
import type { FrameState } from "../../src/video/runtime.js";
import type { ChartPart, ChartRole, StoryboardSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";
import {
  RECT,
  assertNoDuplicateOverrideTargets,
  makeTimelineTargets,
} from "../helpers/video-timeline.js";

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
    return part === "stroke" || part === "label" || part === "backdrop" || part === "leader"
      ? finalFade
      : 1;
  }
  if (chartTarget.kind === "stackedSegment") {
    if (chartTarget.seriesIndex === 1 && t < s1Start) {
      return 0;
    }
    if (part === "stroke" || part === "label" || part === "backdrop" || part === "leader") {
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

  it("releases highlight, emphasisBox, and zoom symmetrically at zero-width untilAt: 1.0 on final beat abutting transitionStartSec", () => {
    const twoPageTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "card-a",
              kind: "box",
              astPath: "pages[0].root.children[0].node",
              rect: { x: 40, y: 40, width: 300, height: 180 },
            },
            {
              id: "card-b",
              kind: "box",
              astPath: "pages[0].root.children[1].node",
              rect: { x: 420, y: 40, width: 300, height: 180 },
            },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "p2-box",
              kind: "box",
              astPath: "pages[1].root",
              rect: { x: 40, y: 40, width: 300, height: 180 },
            },
          ],
          spans: [],
        },
      ],
    };

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.5 },
          beats: [
            {
              id: "b0",
              durationSec: 2.0,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("card-a"),
                  at: 0.0,
                  untilAt: 1.0,
                  dimOpacity: 0.25,
                },
                {
                  effect: "emphasisBox",
                  target: target.node("card-a"),
                  at: 0.0,
                  untilAt: 1.0,
                },
                {
                  effect: "zoom",
                  target: target.node("card-a"),
                  at: 0.0,
                  untilAt: 1.0,
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "b1", durationSec: 1.0, pauseAfter: 0.0 }],
        }),
      ],
    });

    const tl = solveVideoTimeline({
      storyboard: sb,
      targets: twoPageTargets,
      video: { widthPx: 1920, heightPx: 1080, fps: 30 },
    });
    let transFrame: ReturnType<typeof tl.stateAt> | undefined;
    for (let i = 0; i < tl.totalFrames; i += 1) {
      const f = tl.stateAt(i);
      if (f.type === "transition") {
        transFrame = f;
        break;
      }
    }
    expect(transFrame).toBeDefined();
    if (transFrame?.type === "transition") {
      // At transition start (t === relStart === relEnd === 2.0), all three attention actions must release symmetrically.
      expect(transFrame.transition.fromState?.camera).toBeUndefined();
      expect(transFrame.transition.fromState?.spotlight).toBeUndefined();
      expect(transFrame.transition.fromState?.emphasisBoxes).toBeUndefined();
    }
  });

  it("couples only abutting spotlights and preserves full ramp-in duration on non-abutting near-miss gaps (no 1-frame snap)", () => {
    // Reproduces the 0.48 -> 0.52 intra-beat gap on a 6.2s beat with releaseDurationSec=0.25:
    // prev.relStart = 2.976s, prev.relEnd = 3.226s, cur.tStart = 3.224s (gap = 0.248s, 2ms before relEnd).
    // Non-abutting cur MUST keep its default 0.20s ramp-in (not snap in 2ms = 1 frame).
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.25, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-gap",
              durationSec: 6.2,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.25,
                  at: 0.05,
                  untilAt: 0.48,
                },
                {
                  effect: "highlight",
                  target: target.bar("vbars", 3),
                  dimOpacity: 0.25,
                  at: 0.52,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  target: target.node("hero"),
                  dimOpacity: 0.25,
                  at: 0.05,
                  untilAt: 0.48,
                },
                {
                  effect: "highlight",
                  target: target.node("badge"),
                  dimOpacity: 0.25,
                  at: 0.52,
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
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
    });

    // At t = 3.30s (frame 99): 0.076s into cur's 0.20s ramp-in (u = 0.38, wIn = easeInOutCubic(0.38) ≈ 0.2195).
    // With the snap bug (effectiveRampInSec = 0.002s), wIn had already snapped to 1.0 (dim = 0.25, spotlight.opacity = 1.0)!
    const fMidRamp = tl.stateAt(99);
    expect(fMidRamp.type).toBe("frame");
    if (fMidRamp.type === "frame") {
      const m = new Map((fMidRamp.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const expectedW = easeInOutCubic((3.3 - 0.52 * 6.2) / 0.2);
      const expectedDim = 1 - expectedW * 0.75;
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(expectedDim, 6);
      expect(fMidRamp.state.spotlight?.opacity).toBeCloseTo(expectedW, 6);
    }

    // By t = 3.50s (frame 105, well past 3.224 + 0.20 = 3.424s), both pools are fully settled.
    const fSettled = tl.stateAt(105);
    expect(fSettled.type).toBe("frame");
    if (fSettled.type === "frame") {
      const m = new Map((fSettled.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(0.25, 9);
      expect(fSettled.state.spotlight?.opacity).toBeCloseTo(1, 9);
    }

    // Cross-beat near-miss gap: until: "nextBeat" (relEnd = 1.25s) followed by delaySec: 0.24s (tStart = 1.24s)
    // MUST also keep its full 0.20s ramp-in instead of snapping in 0.01s.
    const crossBeatSb = storyboard({
      defaults: { releaseDurationSec: 0.25, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b1",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", 3),
                  dimOpacity: 0.25,
                  delaySec: 0.24,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const crossBeatTl = solveVideoTimeline({
      storyboard: crossBeatSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 25 },
    });
    // At t = 1.32s (frame 33, 0.08s into b1's 0.20s ramp-in; b0 has finished releasing at 1.25s)
    const fCrossMid = crossBeatTl.stateAt(33);
    expect(fCrossMid.type).toBe("frame");
    if (fCrossMid.type === "frame") {
      const m = new Map(
        (fCrossMid.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]),
      );
      const expectedW = easeInOutCubic((1.32 - 1.24) / 0.2);
      expect(
        m.get(frameTargetKey({ type: "chartRole", id: "vbars", role: "data" }))?.opacity,
      ).toBeCloseTo(1 - expectedW * 0.75, 6);
    }
  });

  it("synthesizes deduplicated owner-node cutouts for mixed page-level + sub-target highlight pools with monotonic ramp/cross-fade/release and zero double-dimming", () => {
    const mixedTargets: DocumentTargets = {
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
              rect: { x: 20, y: 20, width: 160, height: 100 },
            },
            {
              id: "card-c",
              kind: "box",
              astPath: "card-c",
              rect: { x: 20, y: 140, width: 160, height: 100 },
            },
            {
              id: "ex-chart",
              kind: "box",
              astPath: "ex-chart",
              rect: { x: 200, y: 20, width: 240, height: 140 },
            },
            {
              id: "chart-b",
              kind: "chart",
              astPath: "ex-chart.child",
              rect: { x: 210, y: 30, width: 220, height: 120 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1", "Q2"],
                series: [],
                marks: [],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    label: "Q1",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 220, y: 50, width: 40, height: 80 },
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "Q2",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 300, y: 40, width: 40, height: 90 },
                  },
                ],
              },
            },
            {
              id: "tbl",
              kind: "table",
              astPath: "tbl",
              rect: { x: 460, y: 20, width: 220, height: 120 },
              detail: {
                type: "table",
                headerRows: [
                  {
                    index: 0,
                    firstCellText: "Metric",
                    rect: { x: 460, y: 20, width: 220, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 460, y: 20, width: 110, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 570, y: 20, width: 110, height: 30 } },
                    ],
                  },
                ],
                bodyRows: [
                  {
                    index: 0,
                    kind: "data",
                    firstCellText: "Rev",
                    rect: { x: 460, y: 50, width: 220, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 460, y: 50, width: 110, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 570, y: 50, width: 110, height: 30 } },
                    ],
                  },
                  {
                    index: 1,
                    kind: "data",
                    firstCellText: "EBITDA",
                    rect: { x: 460, y: 80, width: 220, height: 30 },
                    cells: [
                      { colStart: 0, colSpan: 1, rect: { x: 460, y: 80, width: 110, height: 30 } },
                      { colStart: 1, colSpan: 1, rect: { x: 570, y: 80, width: 110, height: 30 } },
                    ],
                  },
                ],
                columns: [
                  {
                    index: 0,
                    headerText: "Metric",
                    rect: { x: 460, y: 20, width: 110, height: 90 },
                  },
                  { index: 1, headerText: "Val", rect: { x: 570, y: 20, width: 110, height: 90 } },
                ],
              },
            },
            {
              id: "lst",
              kind: "list",
              astPath: "lst",
              rect: { x: 700, y: 20, width: 220, height: 120 },
              detail: {
                type: "list",
                items: [
                  {
                    index: 0,
                    depth: 0,
                    text: "First",
                    rect: { x: 700, y: 20, width: 220, height: 30 },
                  },
                  {
                    index: 1,
                    depth: 0,
                    text: "Second",
                    rect: { x: 700, y: 50, width: 220, height: 30 },
                  },
                ],
              },
            },
            {
              id: "diag",
              kind: "diagram",
              astPath: "diag",
              rect: { x: 200, y: 200, width: 240, height: 160 },
              detail: {
                type: "diagram",
                anchors: [
                  { name: "a", rect: { x: 210, y: 210, width: 60, height: 40 } },
                  { name: "b", rect: { x: 350, y: 210, width: 60, height: 40 } },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "a",
                    toAnchor: "b",
                    labels: [],
                  },
                  {
                    kind: "bus",
                    index: 1,
                    fromAnchor: "a",
                    labels: [],
                    branches: [
                      { index: 0, toAnchor: "b", labels: [] },
                      { index: 1, toAnchor: "a", labels: [] },
                    ],
                  },
                ],
              },
            },
            {
              id: "sk",
              kind: "chart",
              astPath: "sk",
              rect: { x: 460, y: 200, width: 240, height: 160 },
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, nodeIds: ["rev"] },
                  { stageIndex: 1, nodeIds: ["gp", "cogs"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyNode", nodeId: "rev" },
                    label: "Rev",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 470, y: 210, width: 40, height: 120 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "GP",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 620, y: 210, width: 40, height: 60 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "cogs" },
                    label: "COGS",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 620, y: 280, width: 40, height: 50 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "cogs" },
                    hasShape: true,
                    hasLabel: false,
                  },
                ],
              },
            },
            {
              id: "art",
              kind: "image",
              astPath: "art",
              rect: { x: 720, y: 200, width: 120, height: 120 },
              detail: {
                type: "image",
                format: "svg",
                svgElements: [
                  { id: "ring", kind: "path", rect: { x: 730, y: 210, width: 80, height: 80 } },
                ],
              },
            },
          ],
          spans: [
            {
              id: "s1",
              astPath: "card-a.span",
              ownerNodeId: "card-a",
              text: "Key metric",
              rects: [{ x: 30, y: 30, width: 80, height: 14 }],
            },
          ],
        },
      ],
    };

    const video = { widthPx: 960, heightPx: 540, fps: 20 };

    // 1. All sub-target owner kinds + span/svgElement mixed highlights synthesize owner-node cutouts
    //    with padding: 0, radius: 0; enclosing wrapper `[ex-chart, bar(0)]` deduplicates cleanly!
    const allKindsSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            // Beat 0: disjoint node + chart bar
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("card-a"), target.bar("chart-b", 0)],
                  dimOpacity: 0.25,
                },
              ],
            },
            // Beat 1: enclosing wrapper ex-chart + chart-b bar(0) -> MUST emit ONLY 1 cutout (ex-chart)!
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("ex-chart"), target.bar("chart-b", 0)],
                  dimOpacity: 0.25,
                },
              ],
            },
            // Beat 2: table rows/cols/cells + list + diagram anchor/connector/branch + sankeyPath + span + svgElement
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.span("s1"),
                    target.svgElement("art", "ring"),
                    target.tableHeaderRow("tbl", 0),
                    target.tableBodyRow("tbl", 0),
                    target.tableColumn("tbl", 0),
                    target.tableCell("tbl", { row: 1, column: 1 }),
                    target.listItem("lst", 0),
                    target.diagramAnchor("diag", "a"),
                    target.diagramConnector("diag", 0),
                    target.diagramBusBranch("diag", 1, 0),
                    target.sankeyPath("sk", ["rev", "gp"]),
                  ],
                  dimOpacity: 0,
                },
              ],
            },
            // Beat 3: two mixed actions in same cohort with until: "sceneEnd" (Infinity boundaries)
            //         sharing ownerNodeId "chart-b" -> MUST emit only ONE synthetic chart-b cutout!
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("card-a"), target.bar("chart-b", 0)],
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  targets: [target.node("card-c"), target.bar("chart-b", 1)],
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const allKindsTl = solveVideoTimeline({ storyboard: allKindsSb, targets: mixedTargets, video });

    // Beat 0 steady hold (t = 0.35s, frame 7): cutouts for card-a + synthetic chart-b (padding 0, radius 0)
    const b0Hold = allKindsTl.stateAt(7);
    expect(b0Hold.type).toBe("frame");
    if (b0Hold.type === "frame") {
      expect(b0Hold.state.spotlight?.dimOpacity).toBeCloseTo(0.25, 12);
      expect(b0Hold.state.spotlight?.opacity).toBeCloseTo(1, 12);
      expect(b0Hold.state.spotlight?.cutouts).toEqual([
        expect.objectContaining({
          region: { type: "target", target: { type: "node", id: "card-a" } },
          weight: 1,
        }),
        {
          region: { type: "target", target: { type: "node", id: "chart-b" } },
          padding: 0,
          radius: 0,
          weight: 1,
        },
      ]);
      const ovs = new Map((b0Hold.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(
        ovs.get(frameTargetKey({ type: "chartRole", id: "chart-b", role: "data" }))?.opacity,
      ).toBeCloseTo(0.25, 12);
      expect(
        ovs.get(
          frameTargetKey({
            type: "chart",
            id: "chart-b",
            target: { kind: "bar", categoryIndex: 0 },
          }),
        )?.opacity,
      ).toBe(1);
    }

    // Beat 1 steady hold (t = 0.95s, frame 19): enclosing ex-chart covers chart-b -> strictly 1 cutout!
    const b1Hold = allKindsTl.stateAt(19);
    expect(b1Hold.type).toBe("frame");
    if (b1Hold.type === "frame") {
      expect(b1Hold.state.spotlight?.cutouts).toHaveLength(1);
      expect(b1Hold.state.spotlight?.cutouts[0]?.region).toEqual({
        type: "target",
        target: { type: "node", id: "ex-chart" },
      });
    }

    // Beat 2 steady hold (t = 1.55s, frame 31, dimOpacity: 0): span + svgElement + 4 deduplicated owner cutouts
    const b2Hold = allKindsTl.stateAt(31);
    expect(b2Hold.type).toBe("frame");
    if (b2Hold.type === "frame") {
      expect(b2Hold.state.spotlight?.dimOpacity).toBe(0);
      expect(b2Hold.state.spotlight?.opacity).toBe(1);
      const cutoutTargets = (b2Hold.state.spotlight?.cutouts ?? []).map((c) =>
        c.region.type === "target" ? frameTargetKey(c.region.target) : "rect",
      );
      expect(cutoutTargets).toEqual([
        frameTargetKey({ type: "span", id: "s1" }),
        frameTargetKey({ type: "svgElement", id: "art", elementId: "ring" }),
        frameTargetKey({ type: "node", id: "tbl" }),
        frameTargetKey({ type: "node", id: "lst" }),
        frameTargetKey({ type: "node", id: "diag" }),
        frameTargetKey({ type: "node", id: "sk" }),
      ]);
      for (const synthCutout of (b2Hold.state.spotlight?.cutouts ?? []).slice(2)) {
        expect(synthCutout.padding).toBe(0);
        expect(synthCutout.radius).toBe(0);
        expect(synthCutout.weight).toBe(1);
      }
    }

    // Beat 3 steady hold (t = 2.15s, frame 43): card-a, card-c, and a SINGLE chart-b cutout
    const b3Hold = allKindsTl.stateAt(43);
    expect(b3Hold.type).toBe("frame");
    if (b3Hold.type === "frame") {
      const chartCutouts = (b3Hold.state.spotlight?.cutouts ?? []).filter(
        (c) =>
          c.region.type === "target" &&
          c.region.target.type === "node" &&
          c.region.target.id === "chart-b",
      );
      expect(chartCutouts).toHaveLength(1);
    }

    // 2. Monotonicity across ramp-in, pure-page -> mixed cross-fade, mixed -> pure-page cross-fade, and release!
    const crossSb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            // Beat 0 [0..1s]: pure page spotlight on card-a (dimOpacity 0.25)
            {
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("card-a"),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 1 [1..2s]: mixed [card-c, bar(0)] (cross-fades from pure page -> mixed over [1.0..1.4s])
            {
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("card-c"), target.bar("chart-b", 0)],
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            // Beat 2 [2..3s]: pure page spotlight on card-a (cross-fades from mixed -> pure page over [2.0..2.4s],
            // then releases [2.6..3.0s])
            {
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("card-a"),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
          ],
        }),
      ],
    });
    const crossTl = solveVideoTimeline({ storyboard: crossSb, targets: mixedTargets, video });

    const effectiveChartVis = (
      frameIdx: number,
      barIndex: 0 | 1,
    ): { readonly pageVis: number; readonly effective: number } => {
      const unit = crossTl.stateAt(frameIdx);
      expect(unit.type).toBe("frame");
      if (unit.type !== "frame") {
        return { pageVis: 1, effective: 1 };
      }
      const sp = unit.state.spotlight;
      let cutoutW = 0;
      if (sp !== undefined) {
        for (const c of sp.cutouts) {
          if (
            c.region.type === "target" &&
            c.region.target.type === "node" &&
            c.region.target.id === "chart-b"
          ) {
            cutoutW += c.weight ?? 1;
          }
        }
      }
      const pageVis =
        sp === undefined
          ? 1
          : 1 - (1 - Math.min(1, cutoutW)) * (sp.opacity ?? 1) * (1 - sp.dimOpacity);
      const ovs = new Map((unit.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const roleOp =
        ovs.get(frameTargetKey({ type: "chartRole", id: "chart-b", role: "data" }))?.opacity ?? 1;
      const barOp =
        ovs.get(
          frameTargetKey({
            type: "chart",
            id: "chart-b",
            target: { kind: "bar", categoryIndex: barIndex },
          }),
        )?.opacity ?? roleOp;
      return { pageVis, effective: pageVis * barOp };
    };

    // Pure-page -> mixed cross-fade [frames 20..28 = 1.0s..1.4s]:
    // bar(0) rises monotonically 0.25 -> 1.0; sibling bar(1) stays CONSTANT at 0.25 (zero bump/dip!)
    let prevBar0 = 0.25;
    for (let f = 20; f <= 28; f += 1) {
      const v0 = effectiveChartVis(f, 0).effective;
      const v1 = effectiveChartVis(f, 1).effective;
      expect(v0).toBeGreaterThanOrEqual(prevBar0 - 1e-9);
      expect(v0).toBeLessThanOrEqual(1 + 1e-9);
      expect(v1).toBeCloseTo(0.25, 6);
      prevBar0 = v0;
    }
    expect(prevBar0).toBeCloseTo(1.0, 6);

    // Mixed -> pure-page cross-fade [frames 40..48 = 2.0s..2.4s]:
    // bar(0) declines monotonically 1.0 -> 0.25; sibling bar(1) stays CONSTANT at 0.25 (zero bump/dip!)
    prevBar0 = 1.0;
    for (let f = 40; f <= 48; f += 1) {
      const v0 = effectiveChartVis(f, 0).effective;
      const v1 = effectiveChartVis(f, 1).effective;
      expect(v0).toBeLessThanOrEqual(prevBar0 + 1e-9);
      expect(v0).toBeGreaterThanOrEqual(0.25 - 1e-9);
      expect(v1).toBeCloseTo(0.25, 6);
      prevBar0 = v0;
    }
    expect(prevBar0).toBeCloseTo(0.25, 6);
  });
});
