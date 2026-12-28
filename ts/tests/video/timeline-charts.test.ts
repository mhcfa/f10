import { describe, expect, it } from "vitest";

import type { DocumentTargets } from "../../src/audit.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
import { easeOutCubic, lateFade } from "../../src/video/easing.js";
import { frameTargetKey } from "../../src/video/resolver/index.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";
import { assertNoDuplicateOverrideTargets } from "../helpers/video-timeline.js";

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
            id: "xylines",
            kind: "chart",
            astPath: "xylines",
            rect: r,
            detail: {
              type: "chart",
              preset: "xyLines",
              categories: [],
              series: ["Vintage 24", "Baseline"],
              marks: [],
              targets: [
                {
                  target: { kind: "series", seriesIndex: 0 },
                  label: "Vintage 24",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "series", seriesIndex: 1 },
                  label: "Baseline",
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

describe("polymorphic revealChart kinematics across all 18 presets, Sankey skip-stage timing, and auto-late-fade marks (Scenarios 5–6)", () => {
  const allTargets = makeAllPresetsTargets();
  const fps20 = { widthPx: 1280, heightPx: 720, fps: 20 };

  it("emits exact per-preset kinematics for stackedArea, lines, xyLines, footballField, scatter, bubble, pie, donut, treemap, and groupedTreemap and settles to {}", () => {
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
                  target: target.node("xylines"),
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

      // multiScenarioLines & xyLines: strokeReveal on stroke, lateFade on leader/label/backdrop
      for (const chartId of ["lines", "xylines"] as const) {
        expect(
          m.get(
            frameTargetKey({
              type: "chart",
              id: chartId,
              target: { kind: "series", seriesIndex: 0 },
              part: "stroke",
            }),
          )?.strokeReveal?.progress,
        ).toBeCloseTo(easeOutCubic(0.4), 10);
        expect(
          m.get(
            frameTargetKey({
              type: "chart",
              id: chartId,
              target: { kind: "series", seriesIndex: 0 },
              part: "leader",
            }),
          )?.opacity,
        ).toBe(0);
        expect(
          m.get(
            frameTargetKey({
              type: "chart",
              id: chartId,
              target: { kind: "series", seriesIndex: 0 },
              part: "backdrop",
            }),
          )?.opacity,
        ).toBe(0);
      }

      // footballField: Range 0 at u = 0.5 -> shape scaleX (baseline anchor: center in uniform, midpoint in diverging),
      // marker scaled [0.35, 1.0]; Range 1 at u = 0.25 (< 0.35) -> marker opacity 0!
      const ff0Shape = m.get(
        frameTargetKey({
          type: "chart",
          id: "ff",
          target: { kind: "range", rangeIndex: 0 },
          part: "shape",
        }),
      );
      expect(ff0Shape?.transform?.scaleX).toBeCloseTo(easeOutCubic(0.5), 10);
      expect(ff0Shape?.transform?.anchor).toEqual({ type: "baseline" });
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

  it("syncs ChartPart::Leader entrances for stackedTimelineBars (category & series order), scatter, and bubble without emitting leader overrides on timelineBars or groupedBars (Tier 2a Scenario 10)", () => {
    const t2aTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          spans: [],
          nodes: [
            {
              id: "stb",
              kind: "chart",
              astPath: "stb",
              rect: { x: 20, y: 20, width: 300, height: 200 },
              detail: {
                type: "chart",
                preset: "stackedTimelineBars",
                categories: ["Q1", "Q2"],
                series: ["Core", "Cloud", "AI"],
                marks: [],
                targets: [
                  {
                    target: { kind: "stackCategory", categoryIndex: 0 },
                    rect: { x: 40, y: 40, width: 60, height: 120 },
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "stackCategory", categoryIndex: 1 },
                    rect: { x: 140, y: 40, width: 60, height: 120 },
                    hasShape: true,
                    hasLabel: true,
                  },
                  ...[0, 1, 2].map((seriesIndex) => ({
                    target: { kind: "series" as const, seriesIndex },
                    rect: { x: 40, y: 40, width: 160, height: 120 },
                    hasShape: true,
                    hasLabel: true,
                  })),
                ],
              },
            },
            {
              id: "tb",
              kind: "chart",
              astPath: "tb",
              rect: { x: 340, y: 20, width: 300, height: 200 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1", "Q2"],
                series: [],
                marks: [],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    rect: { x: 360, y: 40, width: 60, height: 120 },
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    rect: { x: 460, y: 40, width: 60, height: 120 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "gb",
              kind: "chart",
              astPath: "gb",
              rect: { x: 660, y: 20, width: 280, height: 200 },
              detail: {
                type: "chart",
                preset: "groupedBars",
                categories: ["Q1"],
                series: ["A", "B"],
                marks: [],
                targets: [
                  {
                    target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
                    rect: { x: 680, y: 40, width: 40, height: 100 },
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 1 },
                    rect: { x: 730, y: 40, width: 40, height: 100 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "scat",
              kind: "chart",
              astPath: "scat",
              rect: { x: 20, y: 260, width: 280, height: 200 },
              detail: {
                type: "chart",
                preset: "scatter",
                categories: [],
                series: ["Peers"],
                marks: [],
                targets: [
                  {
                    target: { kind: "series", seriesIndex: 0 },
                    rect: { x: 40, y: 280, width: 200, height: 150 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "bub",
              kind: "chart",
              astPath: "bub",
              rect: { x: 340, y: 260, width: 280, height: 200 },
              detail: {
                type: "chart",
                preset: "bubble",
                categories: [],
                series: ["Peers"],
                marks: [],
                targets: [
                  {
                    target: { kind: "series", seriesIndex: 0 },
                    rect: { x: 360, y: 280, width: 200, height: 150 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "ff-db",
              kind: "chart",
              astPath: "ff-db",
              rect: { x: 660, y: 260, width: 140, height: 200 },
              detail: {
                type: "chart",
                preset: "footballField",
                categories: ["DCF"],
                series: [],
                marks: [],
                targets: [
                  {
                    target: { kind: "range", rangeIndex: 0 },
                    rect: { x: 680, y: 320, width: 100, height: 24 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "gtm-cols",
              kind: "chart",
              astPath: "gtm-cols",
              rect: { x: 810, y: 260, width: 140, height: 200 },
              detail: {
                type: "chart",
                preset: "groupedTreemap",
                categories: [],
                series: [],
                marks: [],
                targets: [
                  {
                    target: { kind: "treemapGroup", groupIndex: 0 },
                    rect: { x: 820, y: 280, width: 60, height: 160 },
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                  },
                  {
                    target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                    rect: { x: 820, y: 280, width: 60, height: 160 },
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                  },
                ],
              },
            },
          ],
        },
      ],
    };

    // 1. `stackedTimelineBars` order="category", `timelineBars`, `groupedBars`, `scatter`, `bubble`, `footballField`, `groupedTreemap`
    const sbCat = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("stb"),
                  order: "category",
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("tb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("gb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("scat"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("bub"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("ff-db"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("gtm-cols"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlCat = solveVideoTimeline({ storyboard: sbCat, targets: t2aTargets, video: fps20 });
    const f16 = tlCat.stateAt(16); // t = 0.8s -> u = 0.8 -> lateFade(0.8, 0.6, 1.0) = 0.5
    expect(f16.type).toBe("frame");
    if (f16.type === "frame") {
      const m = new Map((f16.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      // stackedTimelineBars emits synced `leader` === `label` === 0.5!
      const stbCat1Lbl = m.get(
        frameTargetKey({
          type: "chart",
          id: "stb",
          target: { kind: "stackCategory", categoryIndex: 1 },
          part: "label",
        }),
      );
      const stbCat1Ldr = m.get(
        frameTargetKey({
          type: "chart",
          id: "stb",
          target: { kind: "stackCategory", categoryIndex: 1 },
          part: "leader",
        }),
      );
      expect(stbCat1Lbl?.opacity).toBeCloseTo(0.5, 10);
      expect(stbCat1Ldr?.opacity).toBeCloseTo(0.5, 10);

      // timelineBars & groupedBars must NOT emit any `leader` overrides!
      expect(
        (f16.state.overrides ?? []).some(
          (o) =>
            o.target.type === "chart" &&
            (o.target.id === "tb" || o.target.id === "gb") &&
            o.target.part === "leader",
        ),
      ).toBe(false);

      // scatter & bubble emit synced `leader` === `label` === 0.5!
      for (const id of ["scat", "bub"] as const) {
        const lbl = m.get(
          frameTargetKey({
            type: "chart",
            id,
            target: { kind: "series", seriesIndex: 0 },
            part: "label",
          }),
        );
        const ldr = m.get(
          frameTargetKey({
            type: "chart",
            id,
            target: { kind: "series", seriesIndex: 0 },
            part: "leader",
          }),
        );
        expect(lbl?.opacity).toBeCloseTo(0.5, 10);
        expect(ldr?.opacity).toBeCloseTo(0.5, 10);
      }

      // footballField dumbbell & groupedTreemap columns animate shape/marker/label cleanly.
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "ff-db",
            target: { kind: "range", rangeIndex: 0 },
            part: "marker",
          }),
        )?.transform?.scaleX,
      ).toBeGreaterThan(0);
      expect(
        m.get(
          frameTargetKey({
            type: "chart",
            id: "gtm-cols",
            target: { kind: "treemapGroup", groupIndex: 0 },
            part: "label",
          }),
        )?.opacity,
      ).toBeGreaterThan(0);
    }

    // 2. `stackedTimelineBars` order="series" (3 series, stagger=0.5, dur=0.5):
    //    Series 0: [0.0, 0.5], Series 1: [0.5, 1.0], Series 2 (final): [1.0, 1.5].
    //    At t = 0.45s (Series 0 late-fade u=0.9 -> lblFade=0.75), StackCategory `leader` MUST stay 0
    //    so Series 0..S-2 end-label leaders do NOT leak early!
    //    At t = 1.40s (Series 2 u=0.8 -> finalFade=0.5), StackCategory `leader` === `label` === 0.5!
    const sbSeries = storyboard({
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
                  target: target.node("stb"),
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
    const tlSer = solveVideoTimeline({ storyboard: sbSeries, targets: t2aTargets, video: fps20 });
    const f9 = tlSer.stateAt(9); // t = 0.45s
    const f28 = tlSer.stateAt(28); // t = 1.40s
    const f34 = tlSer.stateAt(34); // t = 1.70s (resting `{}`)
    expect(f9.type).toBe("frame");
    expect(f28.type).toBe("frame");
    expect(f34.type).toBe("frame");
    if (f9.type === "frame" && f28.type === "frame" && f34.type === "frame") {
      const m9 = new Map((f9.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      const cat1LeaderKey = frameTargetKey({
        type: "chart",
        id: "stb",
        target: { kind: "stackCategory", categoryIndex: 1 },
        part: "leader",
      });
      const cat1LabelKey = frameTargetKey({
        type: "chart",
        id: "stb",
        target: { kind: "stackCategory", categoryIndex: 1 },
        part: "label",
      });
      expect(m9.get(cat1LeaderKey)?.opacity).toBe(0);
      expect(m9.get(cat1LabelKey)?.opacity).toBe(0);

      const m28 = new Map((f28.state.overrides ?? []).map((o) => [frameTargetKey(o.target), o]));
      expect(m28.get(cat1LeaderKey)?.opacity).toBeCloseTo(0.5, 10);
      expect(m28.get(cat1LabelKey)?.opacity).toBeCloseTo(0.5, 10);

      expect(f34.state).toEqual({});
    }
  });

  it("emits lollipop ChartPart::Marker pop-in kinematics on timelineBars and horizontalBars without leader overrides or multi-series bar marker overrides (Lollipop Scenario 6)", () => {
    const r = { x: 0, y: 0, width: 300, height: 180 };
    const lollipopTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          spans: [],
          nodes: [
            {
              id: "tb-lolli",
              kind: "chart",
              astPath: "tb-lolli",
              rect: r,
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
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "Q2",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "hb-lolli",
              kind: "chart",
              astPath: "hb-lolli",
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
              id: "gb",
              kind: "chart",
              astPath: "gb",
              rect: r,
              detail: {
                type: "chart",
                preset: "groupedBars",
                categories: ["Q1"],
                series: ["A", "B"],
                marks: [],
                targets: [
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
                ],
              },
            },
            {
              id: "stb",
              kind: "chart",
              astPath: "stb",
              rect: r,
              detail: {
                type: "chart",
                preset: "stackedTimelineBars",
                categories: ["Q1"],
                series: ["A"],
                marks: [],
                targets: [
                  {
                    target: { kind: "stackCategory", categoryIndex: 0 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "ghb",
              kind: "chart",
              astPath: "ghb",
              rect: r,
              detail: {
                type: "chart",
                preset: "groupedHorizontalBars",
                categories: ["North"],
                series: ["A"],
                marks: [],
                targets: [
                  {
                    target: { kind: "groupedBar", categoryIndex: 0, seriesIndex: 0 },
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "shb",
              kind: "chart",
              astPath: "shb",
              rect: r,
              detail: {
                type: "chart",
                preset: "stackedHorizontalBars",
                categories: ["North"],
                series: ["A"],
                marks: [],
                targets: [
                  {
                    target: { kind: "stackCategory", categoryIndex: 0 },
                    hasShape: true,
                    hasLabel: true,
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
          pageId: "p1",
          beats: [
            {
              durationSec: 1.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("tb-lolli"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("hb-lolli"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("gb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("stb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("ghb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("shb"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets: lollipopTargets, video: fps20 });

    // Frame 4: t = 0.2s -> u = 0.2 (< 0.35): stems grow from baseline, dots hidden (`opacity: 0`), labels held at 0.
    // Frame 10: t = 0.5s -> u = 0.5: stems at easeOutCubic(0.5), dots pop uniformly (`scaleX == scaleY`), labels still 0.
    // Frame 16: t = 0.8s -> u = 0.8: dots continue uniform pop-in, labels fade at lateFade(0.8, 0.6, 1.0) = 0.5.
    // Frame 24: t = 1.2s -> settled resting `{}`.
    for (const [frameIdx, u] of [
      [4, 0.2],
      [10, 0.5],
      [16, 0.8],
    ] as const) {
      const f = tl.stateAt(frameIdx);
      expect(f.type).toBe("frame");
      if (f.type !== "frame") continue;
      assertNoDuplicateOverrideTargets(f.state);
      const ovs = f.state.overrides ?? [];
      const m = new Map(ovs.map((o) => [frameTargetKey(o.target), o]));

      // Zero `leader` overrides on `timelineBars` or `horizontalBars`.
      expect(
        ovs.some(
          (o) =>
            o.target.type === "chart" &&
            (o.target.id === "tb-lolli" || o.target.id === "hb-lolli") &&
            o.target.part === "leader",
        ),
      ).toBe(false);

      // Multi-series bar presets emit ZERO `marker` overrides.
      expect(
        ovs.some(
          (o) =>
            o.target.type === "chart" &&
            (o.target.id === "gb" ||
              o.target.id === "stb" ||
              o.target.id === "ghb" ||
              o.target.id === "shb") &&
            o.target.part === "marker",
        ),
      ).toBe(false);

      for (const [id, axis] of [
        ["tb-lolli", "y"],
        ["hb-lolli", "x"],
      ] as const) {
        const shape = m.get(
          frameTargetKey({
            type: "chart",
            id,
            target: { kind: "bar", categoryIndex: 0 },
            part: "shape",
          }),
        );
        expect(shape?.transform?.anchor).toEqual({ type: "baseline" });
        if (axis === "y") {
          expect(shape?.transform?.scaleY).toBeCloseTo(easeOutCubic(u), 10);
          expect(shape?.transform?.scaleX).toBeUndefined();
        } else {
          expect(shape?.transform?.scaleX).toBeCloseTo(easeOutCubic(u), 10);
          expect(shape?.transform?.scaleY).toBeUndefined();
        }

        const marker = m.get(
          frameTargetKey({
            type: "chart",
            id,
            target: { kind: "bar", categoryIndex: 0 },
            part: "marker",
          }),
        );
        if (u < 0.35) {
          expect(marker?.opacity).toBe(0);
          expect(marker?.transform).toBeUndefined();
        } else {
          const expectedScale = easeOutCubic((u - 0.35) / 0.65);
          expect(marker?.opacity).toBeUndefined();
          expect(marker?.transform?.scaleX).toBeCloseTo(expectedScale, 10);
          expect(marker?.transform?.scaleY).toBeCloseTo(expectedScale, 10);
          expect(marker?.transform?.scaleX).toBe(marker?.transform?.scaleY);
        }

        const expectedLabelOpacity = lateFade(u, 0.6, 1.0);
        for (const part of ["label", "backdrop"] as const) {
          const ov = m.get(
            frameTargetKey({
              type: "chart",
              id,
              target: { kind: "bar", categoryIndex: 0 },
              part,
            }),
          );
          expect(ov?.opacity).toBeCloseTo(expectedLabelOpacity, 10);
        }
      }
    }

    const settled = tl.stateAt(24);
    expect(settled.type).toBe("frame");
    if (settled.type === "frame") {
      expect(settled.state).toEqual({});
    }
  });
});
