import { describe, expect, it } from "vitest";

import type { DocumentTargets, NodeTargetInfo } from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
import { frameTargetKey } from "../../src/video/resolver/index.js";
import type { FrameState } from "../../src/video/runtime.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import type { StoryboardSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";
import { assertFrameUnit } from "../helpers/assertions.js";
import { assertMonotonic, makeTimelineTargets } from "../helpers/video-timeline.js";

function overrideOpacity(state: FrameState, key: string): number {
  const found = (state.overrides ?? []).find((o) => frameTargetKey(o.target) === key);
  return found?.opacity ?? 1;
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
      expect(sc0?.transitionStartFrame).toBeGreaterThanOrEqual(sc0?.beats[1]?.activeEndFrame ?? 0);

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
      const u = assertFrameUnit(markAndSharedTl.stateAt(f), `markEntry frame ${f}`);
      // Under a mark highlight, data role dims monotonically 0.24 -> 0.30 while mark role also stays bounded
      markEntryCurve.push(
        pageVisibilityFor(u.state, "ch-rev") * overrideOpacity(u.state, chartDataKey),
      );
      const markEff = pageVisibilityFor(u.state, "ch-rev") * overrideOpacity(u.state, chartMarkKey);
      expect(markEff).toBeGreaterThanOrEqual(0.24 - 1e-6);
      expect(markEff).toBeLessThanOrEqual(0.3 + 1e-6);
    }
    expect(markEntryCurve).toHaveLength(13);
    assertMonotonic(markEntryCurve, 0.24, 0.3, "chart mark entry data peer");

    // Shared-cutout Beat 1 -> Beat 2 [frames 60..72]: ex-chart cutout stays at 1.0, so ch-rev data role stays rock-steady at 0.30!
    let sharedCutoutFrames = 0;
    for (let f = 60; f <= 72; f += 1) {
      const u = assertFrameUnit(markAndSharedTl.stateAt(f), `sharedCutout frame ${f}`);
      sharedCutoutFrames += 1;
      expect(pageVisibilityFor(u.state, "ch-rev")).toBeCloseTo(1, 12);
      expect(overrideOpacity(u.state, chartDataKey)).toBeCloseTo(0.3, 12);
    }
    expect(sharedCutoutFrames).toBe(13);

    // Table header row entry [frames 90..102]: body peers rise monotonically 0.24 -> 0.32
    const hdrEntryBodyCurve: number[] = [];
    for (let f = 90; f <= 102; f += 1) {
      const u = assertFrameUnit(markAndSharedTl.stateAt(f), `hdrEntry frame ${f}`);
      hdrEntryBodyCurve.push(
        pageVisibilityFor(u.state, "tbl-pnl") * overrideOpacity(u.state, tblPeerRowKey),
      );
    }
    expect(hdrEntryBodyCurve).toHaveLength(13);
    assertMonotonic(hdrEntryBodyCurve, 0.24, 0.32, "table header row entry body peer");
  });

  it("fails fast with MISSING_BEAT_DURATION on caption-only beats without timing while allowing pure pause beats (Scenario 5)", () => {
    const captionOnlySb = storyboard({
      scenes: [scene({ pageId: "p1", beats: [{ caption: "Caption without timing" }] })],
    });
    let caught: unknown;
    try {
      solveVideoTimeline({ storyboard: captionOnlySb, targets, video: VIDEO_PRESETS["1080p"] });
    } catch (err: unknown) {
      caught = err;
    }
    expect(caught).toBeInstanceOf(F10Error);
    if (isF10Error(caught)) {
      expect(caught.code).toBe("INVALID_VALUE");
      expect(caught.message).toContain("MISSING_BEAT_DURATION");
    }

    // Pure pause beat (pauseAfter > 0, no caption, no audioFile, no durationSec) succeeds with activeDurationSec: 0
    const pauseOnlySb = storyboard({
      scenes: [scene({ pageId: "p1", beats: [{ id: "pause-only", pauseAfter: 0.75 }] })],
    });
    const pauseTl = solveVideoTimeline({
      storyboard: pauseOnlySb,
      targets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(pauseTl.totalFrames).toBeGreaterThan(0);
    expect(pauseTl.scenes[0]?.beats[0]?.activeDurationSec).toBe(0);
    expect(pauseTl.scenes[0]?.beats[0]?.activeEndFrame).toBe(0);
    expect(pauseTl.scenes[0]?.beats[0]?.pauseAfterSec).toBe(0.75);

    // Supplying beatDurations satisfies caption-only beats deterministically
    const withDurations = solveVideoTimeline({
      storyboard: captionOnlySb,
      targets,
      video: VIDEO_PRESETS["1080p"],
      beatDurations: { "scene-0.beat-0": 1.2 },
    });
    expect(withDurations.scenes[0]?.beats[0]?.activeDurationSec).toBe(1.2);
  });

  it("validates raw unbuilt StoryboardSpec inputs upfront while preserving collected audit errors", () => {
    const invalidRawSpecs: readonly unknown[] = [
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
      // Mutually exclusive audioFile + durationSec on raw spec
      {
        scenes: [{ pageId: "p1", beats: [{ audioFile: "a.wav", durationSec: 1 }] }],
      },
      // Removed voice / pronunciations / say fields on raw specs
      {
        voice: { provider: "openai", voiceId: "alloy" },
        scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }],
      },
      {
        pronunciations: { FY26E: "twenty six" },
        scenes: [{ pageId: "p1", beats: [{ pauseAfter: 1 }] }],
      },
      {
        scenes: [{ pageId: "p1", beats: [{ say: "spoken", durationSec: 1 }] }],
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
        Reflect.apply(solveVideoTimeline, undefined, [
          { storyboard: rawSpec, targets, video: VIDEO_PRESETS["1080p"] },
        ]),
      );
      expectInvalidValue(() =>
        Reflect.apply(auditVideoTimeline, undefined, [
          { storyboard: rawSpec, targets, video: VIDEO_PRESETS["1080p"] },
        ]),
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

  it("solves morph transition duration precedence (0.6s default, defaults.transitionDurationSec, explicit durationSec), pause validation, uncoalesced FrameRuns, and final-scene cut (Scenario 2)", () => {
    const fps = 30;
    const video = { widthPx: 1280, heightPx: 720, fps };
    const morphTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "shared-card",
              kind: "box",
              astPath: "pages[0].root",
              rect: { x: 40, y: 40, width: 200, height: 100 },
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
              id: "shared-card",
              kind: "box",
              astPath: "pages[1].root",
              rect: { x: 400, y: 180, width: 320, height: 180 },
            },
            {
              id: "p2-extra",
              kind: "box",
              astPath: "pages[1].root.child",
              rect: { x: 420, y: 200, width: 100, height: 40 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Omitted defaults.transitionDurationSec & omitted pauseAfter:
    //    - "morph" shorthand resolves to 0.6s (matching DEFAULT_SCENE_END_PAUSE_SEC = 0.6s -> 0 errors!)
    //    - "fade" and "slide" shorthands still resolve to 0.35s!
    const defaultMorphSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: "morph",
          beats: [
            {
              id: "m0",
              durationSec: 1.0,
              actions: [
                { effect: "highlight", target: target.node("shared-card"), until: "sceneEnd" },
              ],
            },
          ],
        }),
        scene({
          pageId: "p2",
          transition: "morph", // final scene -> resolves to cut!
          beats: [
            {
              id: "m1",
              durationSec: 1.0,
              pauseAfter: 0.1, // < 0.6s, must NOT fail because final scene resolves to cut!
              actions: [{ effect: "reveal", target: target.node("p2-extra"), durationSec: 0.4 }],
            },
          ],
        }),
      ],
    });

    const defaultAudit = auditVideoTimeline({
      storyboard: defaultMorphSb,
      targets: morphTargets,
      video,
    });
    expect(defaultAudit.hasErrors).toBe(false);
    expect(defaultAudit.errorCount).toBe(0);
    expect(defaultAudit.warningCount).toBe(0);

    const tl = solveVideoTimeline({ storyboard: defaultMorphSb, targets: morphTargets, video });
    const sc0 = tl.scenes[0];
    const sc1 = tl.scenes[1];
    expect(sc0?.transition).toEqual({ type: "morph" });
    expect(sc0?.transitionFrames).toBe(Math.round(0.6 * fps));
    expect(sc1?.transition).toEqual({ type: "cut" });
    expect(sc1?.transitionFrames).toBe(0);

    // Every morph transition FrameRun is uncoalesced (repeatCount === 1, isStaticHold === false),
    // carries kind: { type: "morph" }, monotonically increasing easeInOutCubic progress in (0, 1),
    // fromState at sc0.transitionStartSec (preserving until: "sceneEnd" spotlight), and
    // toState at sc1.startSec (hiding beat-0 reveal on p2-extra)!
    const morphRuns = tl.renderPlan.filter((r) => r.unit.type === "transition");
    expect(morphRuns).toHaveLength(Math.round(0.6 * fps));
    let prevProgress = 0;
    for (let k = 0; k < morphRuns.length; k += 1) {
      const run = morphRuns[k];
      expect(run).toBeDefined();
      if (run === undefined || run.unit.type !== "transition") {
        continue;
      }
      expect(run.repeatCount).toBe(1);
      expect(run.isStaticHold).toBe(false);
      expect(run.unit.transition.kind).toEqual({ type: "morph" });
      expect(run.unit.transition.progress).toBeGreaterThan(prevProgress);
      expect(run.unit.transition.progress).toBeLessThan(1);
      prevProgress = run.unit.transition.progress;
      expect(run.unit.transition.fromState?.spotlight).toBeDefined();
      expect(
        run.unit.transition.toState?.overrides?.some(
          (ov) => ov.target.type === "node" && ov.target.id === "p2-extra" && ov.opacity === 0,
        ),
      ).toBe(true);
    }

    // Verify omitted-default fade & slide still resolve to 0.35s
    for (const nonMorphTr of [
      "fade" as const,
      { type: "slide" as const, direction: "left" as const },
    ]) {
      const nonMorphTl = solveVideoTimeline({
        storyboard: storyboard({
          scenes: [
            scene({ pageId: "p1", transition: nonMorphTr, beats: [{ durationSec: 1.0 }] }),
            scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
          ],
        }),
        targets: morphTargets,
        video,
      });
      expect(nonMorphTl.scenes[0]?.transitionFrames).toBe(Math.round(0.35 * fps));
    }

    // 2. Explicit defaults.transitionDurationSec overrides 0.6s for "morph" shorthand
    const defaultOverrideTl = solveVideoTimeline({
      storyboard: storyboard({
        defaults: { sceneEndPauseSec: 0.45, transitionDurationSec: 0.45 },
        scenes: [
          scene({ pageId: "p1", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      targets: morphTargets,
      video,
    });
    expect(defaultOverrideTl.scenes[0]?.transitionFrames).toBe(Math.round(0.45 * fps));

    // 3. Explicit transition.durationSec overrides defaults.transitionDurationSec
    const explicitOverrideTl = solveVideoTimeline({
      storyboard: storyboard({
        defaults: { sceneEndPauseSec: 0.9, transitionDurationSec: 0.45 },
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", durationSec: 0.8 },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      targets: morphTargets,
      video,
    });
    expect(explicitOverrideTl.scenes[0]?.transitionFrames).toBe(Math.round(0.8 * fps));

    // 4. pauseAfter < transitionDurationSec (pauseAfter: 0, shortened defaults.sceneEndPauseSec, or explicit > pauseAfter)
    //    emits hard error INVALID_TRANSITION_DURATION
    for (const badSb of [
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: "morph",
            beats: [{ durationSec: 1.0, pauseAfter: 0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      storyboard({
        defaults: { sceneEndPauseSec: 0.4 },
        scenes: [
          scene({ pageId: "p1", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", durationSec: 0.8 },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
    ]) {
      const badReport = auditVideoTimeline({ storyboard: badSb, targets: morphTargets, video });
      expect(badReport.hasErrors).toBe(true);
      const trErrs = badReport.diagnostics.filter((d) => d.code === "INVALID_TRANSITION_DURATION");
      expect(trErrs).toHaveLength(1);
      expect(trErrs[0]?.message).toContain("morph");
    }
  });

  it("forwards non-empty morph exclude/pairs onto TransitionSpec.kind and omits empty arrays (Scenario 10)", () => {
    const overrideTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "hdr",
              kind: "box",
              astPath: "pages[0].root.children[0].node",
              rect: { x: 0, y: 0, width: 100, height: 20 },
            },
            {
              id: "a",
              kind: "box",
              astPath: "pages[0].root.children[1].node",
              rect: { x: 0, y: 30, width: 100, height: 20 },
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
              id: "hdr",
              kind: "box",
              astPath: "pages[1].root.children[0].node",
              rect: { x: 0, y: 0, width: 100, height: 20 },
            },
            {
              id: "b",
              kind: "box",
              astPath: "pages[1].root.children[1].node",
              rect: { x: 100, y: 30, width: 100, height: 20 },
            },
          ],
          spans: [],
        },
      ],
    };
    const video = { widthPx: 640, heightPx: 360, fps: 10 };

    const tlOverrides = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              durationSec: 0.6,
              exclude: ["hdr"],
              pairs: [{ from: "a", to: "b" }],
            },
            beats: [{ durationSec: 0.4, pauseAfter: 0.6 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 0.4 }] }),
        ],
      }),
      targets: overrideTargets,
      video,
    });
    const ovRun = tlOverrides.renderPlan.find((r) => r.unit.type === "transition");
    expect(ovRun?.unit.type).toBe("transition");
    if (ovRun?.unit.type === "transition") {
      expect(ovRun.unit.transition.kind).toEqual({
        type: "morph",
        exclude: ["hdr"],
        pairs: [{ from: "a", to: "b" }],
      });
    }

    const tlPlain = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", exclude: [], pairs: [] },
            beats: [{ durationSec: 0.4, pauseAfter: 0.6 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 0.4 }] }),
        ],
      }),
      targets: overrideTargets,
      video,
    });
    const plainRun = tlPlain.renderPlan.find((r) => r.unit.type === "transition");
    expect(plainRun?.unit.type).toBe("transition");
    if (plainRun?.unit.type === "transition") {
      expect(plainRun.unit.transition.kind).toEqual({ type: "morph" });
      expect(JSON.stringify(plainRun.unit.transition.kind)).toBe('{"type":"morph"}');
    }
  });
});
