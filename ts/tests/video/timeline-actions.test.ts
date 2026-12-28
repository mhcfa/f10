import { describe, expect, it } from "vitest";

import { scene, storyboard, target } from "../../src/video/builders.js";
import { easeOutCubic } from "../../src/video/easing.js";
import { frameTargetKey } from "../../src/video/resolver/index.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";
import {
  assertNoDuplicateOverrideTargets,
  makeTimelineTargets,
} from "../helpers/video-timeline.js";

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
            part: "backdrop",
          }),
        )?.opacity,
      ).toBe(0);
      expect(
        map5.get(
          frameTargetKey({
            type: "chart",
            id: "vbars",
            target: { kind: "mark", markIndex: 1 },
            part: "arrowhead",
          }),
        )?.opacity,
      ).toBe(0);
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
      expect(
        map9.get(
          frameTargetKey({
            type: "chart",
            id: "vbars",
            target: { kind: "mark", markIndex: 1 },
            part: "backdrop",
          }),
        )?.opacity,
      ).toBeCloseTo(calloutLabel?.opacity ?? -1, 10);
      expect(
        map9.get(
          frameTargetKey({
            type: "chart",
            id: "vbars",
            target: { kind: "mark", markIndex: 1 },
            part: "arrowhead",
          }),
        )?.opacity,
      ).toBeCloseTo(calloutLabel?.opacity ?? -1, 10);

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
