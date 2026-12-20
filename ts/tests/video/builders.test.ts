import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../../src/errors.js";
import {
  barTarget,
  beat,
  bridgeStepTarget,
  chartRoleTarget,
  diagramBusBranchTarget,
  diagramConnectorLabelTarget,
  diagramConnectorTarget,
  donutCenterTarget,
  groupedBarTarget,
  listItemTarget,
  markTarget,
  nodeTarget,
  rangeTarget,
  sankeyLinkTarget,
  sankeyNodeTarget,
  sankeyStageTarget,
  scene,
  seriesTarget,
  sliceTarget,
  stackCategoryTarget,
  stackedSegmentTarget,
  storyboard,
  tableBodyRowTarget,
  tableColumnTarget,
  tableHeaderRowTarget,
  tileTarget,
  treemapGroupTarget,
  xyPointTarget,
} from "../../src/video/builders.js";

function expectInvalidValue(fn: () => unknown): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error("expected F10Error");
  }
  expect(caught.code).toBe("INVALID_VALUE");
  return caught;
}

describe("storyboard DSL and 25-variant target builders (Scenario 1)", () => {
  it("constructs canonical deep-frozen TargetSelectors across all 25 target builders", () => {
    const selectors = [
      nodeTarget("hero"),
      chartRoleTarget("rev", "data"),
      barTarget("rev", "Q4", "shape"),
      groupedBarTarget("grp", { category: 0, series: "North" }),
      stackedSegmentTarget("stk", { category: "FY26", series: 1 }, "label"),
      stackCategoryTarget("stk", 2, "stroke"),
      bridgeStepTarget("brg", "FX"),
      seriesTarget("lines", "Base"),
      rangeTarget("ff", 0),
      xyPointTarget("scat", { series: "Peers", point: "Acme" }),
      sliceTarget("pie", "Cloud"),
      donutCenterTarget("don", "label"),
      tileTarget("tm", "SaaS"),
      tileTarget("gtm", { group: "EMEA", item: 0 }),
      treemapGroupTarget("gtm", "APAC"),
      sankeyStageTarget("sk", 1),
      sankeyNodeTarget("sk", "rev_id"),
      sankeyNodeTarget("sk", { label: "Operating Profit" }),
      sankeyLinkTarget("sk", { sourceId: "a", targetId: "b" }),
      markTarget("rev", 0),
      markTarget("rev", { kind: "growthArrow", index: 0 }, "stroke"),
      markTarget("rev", { kind: "referenceLine" }),
      markTarget("rev", { label: "Target", kind: "callout" }),
      tableHeaderRowTarget("tbl", 0),
      tableBodyRowTarget("tbl", "EBITDA"),
      tableColumnTarget("tbl", "FY26E"),
      listItemTarget("lst", 2),
      diagramConnectorTarget("diag", 0),
      diagramConnectorTarget("diag", { fromAnchor: "a", toAnchor: "b" }),
      diagramConnectorTarget("diag", { fromAnchor: "hub" }),
      diagramBusBranchTarget("diag", { fromAnchor: "hub" }, "leaf-1"),
      diagramConnectorLabelTarget("diag", {
        connector: { fromAnchor: "hub" },
        branch: 0,
        label: { elementId: "lbl-1" },
      }),
      diagramConnectorLabelTarget("diag", {
        connector: 0,
        label: 0,
      }),
    ];

    expect(selectors).toHaveLength(33);
    for (const sel of selectors) {
      expect(Object.isFrozen(sel)).toBe(true);
    }

    expect(nodeTarget("hero")).toEqual({ type: "node", id: "hero" });
    expect(markTarget("rev", { kind: "growthArrow", index: 0 }, "stroke")).toEqual({
      type: "chart",
      id: "rev",
      target: {
        kind: "mark",
        mark: { by: "kindIndex", kind: "growthArrow", index: 0 },
      },
      part: "stroke",
    });
    expect(sankeyNodeTarget("sk", "rev_id")).toEqual({
      type: "chart",
      id: "sk",
      target: { kind: "sankeyNode", node: { by: "id", nodeId: "rev_id" } },
    });
    expect(diagramConnectorTarget("diag", { fromAnchor: "a", toAnchor: "b" })).toEqual({
      type: "diagramConnector",
      id: "diag",
      connector: { by: "edge", fromAnchor: "a", toAnchor: "b" },
    });
    expect(diagramConnectorTarget("diag", { fromAnchor: "hub" })).toEqual({
      type: "diagramConnector",
      id: "diag",
      connector: { by: "bus", fromAnchor: "hub" },
    });
    expect(
      diagramConnectorLabelTarget("diag", {
        connector: 0,
        label: { elementId: "lbl-1" },
      }),
    ).toEqual({
      type: "diagramConnectorLabel",
      id: "diag",
      connector: { by: "index", index: 0 },
      label: { by: "elementId", elementId: "lbl-1" },
    });
  });

  it("constructs canonical frozen StoryboardSpec with transition shorthands and all 14 actions", () => {
    const sb = storyboard({
      voice: { provider: "gemini", voiceId: "Kore", speed: 1.05, languageCode: "en-US" },
      pronunciations: { FY26E: "fiscal twenty six estimate" },
      captions: {
        mode: "slot",
        target: "caption-slot",
        fit: "fixed",
        hideWhenEmpty: false,
        maxLines: 2,
      },
      defaults: {
        beatPauseSec: 0.35,
        sceneEndPauseSec: 0.6,
        transitionDurationSec: 0.35,
        dimOpacity: 0.25,
        releaseDurationSec: 0.25,
        emphasisColor: "#0F766E",
      },
      targetDurationSec: 30,
      scenes: [
        scene({
          id: "s1",
          pageId: "p1",
          transition: "fade",
          captions: { mode: "slot", fit: "hug", maxLines: 3 },
          beats: [
            beat({
              id: "b1",
              caption: "Intro\ncaption",
              pauseAfter: 0.4,
              actions: [
                { effect: "reveal", target: nodeTarget("hero"), from: "up", distancePt: 10 },
                { effect: "popIn", target: nodeTarget("badge"), fromScale: 0.85, overshoot: 1.04 },
                { effect: "wipe", target: nodeTarget("panel"), direction: "leftToRight" },
                {
                  effect: "typewriter",
                  target: nodeTarget("title"),
                  unit: "word",
                  cursor: { width: 2, color: "#0F766E", opacity: 0.9 },
                },
                { effect: "growBars", target: nodeTarget("bars"), order: "category" },
                { effect: "stepBridge", target: nodeTarget("bridge"), staggerSec: 0.08 },
                {
                  effect: "drawLine",
                  target: seriesTarget("lines", 0),
                  mode: "sequential",
                  arrowhead: "trackTip",
                  markers: "alongStroke",
                },
                {
                  effect: "drawConnector",
                  target: nodeTarget("diag"),
                  includeLabels: true,
                },
                {
                  effect: "revealRows",
                  target: nodeTarget("tbl"),
                  includeHeader: false,
                  groupSubtrees: true,
                },
                {
                  effect: "highlight",
                  target: barTarget("bars", 0),
                  dimOpacity: 0.2,
                  until: "nextBeat",
                },
                {
                  effect: "focusRow",
                  target: tableBodyRowTarget("tbl", 0),
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  rect: { x: 10, y: 20, width: 100, height: 50 },
                  strokeColor: "#0F766E",
                  strokeStyle: "dashed",
                  pulse: false,
                },
                {
                  effect: "pulse",
                  target: nodeTarget("badge"),
                  scale: 1.08,
                  rotateDeg: 2,
                  count: 2,
                },
                {
                  effect: "kenBurns",
                  target: nodeTarget("photo"),
                  fromScale: 1.0,
                  toScale: 1.08,
                  fromPanX: -4,
                  toPanX: 4,
                },
              ],
            }),
          ],
        }),
        scene({
          pageId: "p2",
          transition: "cut",
          beats: [{ id: "b2", pauseAfter: 0.5 }],
        }),
      ],
    });

    expect(Object.isFrozen(sb)).toBe(true);
    expect(Object.isFrozen(sb.scenes)).toBe(true);
    expect(Object.isFrozen(sb.scenes[0])).toBe(true);
    expect(Object.isFrozen(sb.scenes[0]?.beats[0]?.actions)).toBe(true);
    expect(sb.scenes[0]?.transition).toEqual({ type: "fade" });
    expect(sb.scenes[1]?.transition).toEqual({ type: "cut" });
  });

  it("rejects unknown own keys, prototype-chain keys, non-finite numbers, bad indices, malformed emphasisBox, duplicate beat ids, and cycles", () => {
    // Unknown own keys (even undefined)
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [{ scenes: [], unknownKey: undefined }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(scene, undefined, [{ pageId: "p1", beats: [], extra: 1 }]),
    );
    expectInvalidValue(() => Reflect.apply(beat, undefined, [{ extra: true }]));
    expectInvalidValue(() =>
      Reflect.apply(groupedBarTarget, undefined, ["c", { category: 0, series: 0, extra: 1 }]),
    );

    // Non-finite numbers and f32 overflow
    expectInvalidValue(() => beat({ durationSec: Number.NaN }));
    expectInvalidValue(() => beat({ pauseAfter: Number.POSITIVE_INFINITY }));
    expectInvalidValue(() => beat({ durationSec: 1e300 }));
    expectInvalidValue(() => storyboard({ targetDurationSec: 0, scenes: [] }));
    expectInvalidValue(() => storyboard({ defaults: { dimOpacity: 1 }, scenes: [] }));
    expectInvalidValue(() => storyboard({ defaults: { emphasisColor: "not-hex" }, scenes: [] }));

    // Negative / non-integer indices
    expectInvalidValue(() => barTarget("rev", -1));
    expectInvalidValue(() => barTarget("rev", 1.5));
    expectInvalidValue(() => markTarget("rev", -1));
    expectInvalidValue(() => diagramConnectorTarget("d", 0.25));

    // Malformed emphasisBox (both target & rect, neither, or non-positive rect)
    expectInvalidValue(() =>
      beat({
        actions: [
          {
            effect: "emphasisBox",
            target: nodeTarget("a"),
            rect: { x: 0, y: 0, width: 10, height: 10 },
          },
        ],
      }),
    );
    expectInvalidValue(() => beat({ actions: [{ effect: "emphasisBox" }] }));
    expectInvalidValue(() =>
      beat({
        actions: [
          {
            effect: "emphasisBox",
            rect: { x: 0, y: 0, width: 0, height: 10 },
          },
        ],
      }),
    );

    // Control characters in caption text (non-\n)
    expectInvalidValue(() => beat({ caption: "bad\u0007bell" }));
    expectInvalidValue(() => beat({ caption: "bad\rcarriage" }));

    // Strict slot-only caption validation & cross-level inheritance (Scenario 6)
    // 1. Slot-only fields rejected on mode: "sidecar", "none", or omitted storyboard mode
    for (const mode of [undefined, "sidecar", "none"] as const) {
      for (const slotField of [
        { target: "cap-slot" },
        { fit: "fixed" as const },
        { hideWhenEmpty: true },
        { maxLines: 2 },
      ]) {
        expectInvalidValue(() =>
          storyboard({
            captions: mode === undefined ? slotField : { mode, ...slotField },
            scenes: [],
          }),
        );
      }
    }

    // 2. Scene omitting mode with slot-only fields when storyboard mode !== "slot"
    expectInvalidValue(() =>
      storyboard({
        captions: { mode: "sidecar" },
        scenes: [{ pageId: "p1", captions: { target: "cap-slot" }, beats: [] }],
      }),
    );
    expectInvalidValue(() =>
      storyboard({
        scenes: [{ pageId: "p1", captions: { fit: "hug" }, beats: [] }],
      }),
    );

    // 3. Effective mode: "slot" missing effective target
    expectInvalidValue(() =>
      storyboard({
        captions: { mode: "slot" },
        scenes: [{ pageId: "p1", beats: [] }],
      }),
    );
    expectInvalidValue(() =>
      storyboard({
        captions: { mode: "sidecar" },
        scenes: [{ pageId: "p1", captions: { mode: "slot" }, beats: [] }],
      }),
    );
    // Storyboard with mode: "slot" and no target is valid ONLY if every scene overrides mode or supplies target
    const perSceneSlotTarget = storyboard({
      captions: { mode: "slot", fit: "fixed" },
      scenes: [
        scene({ pageId: "p1", captions: { target: "slot-a" }, beats: [{ pauseAfter: 1 }] }),
        scene({ pageId: "p2", captions: { mode: "none" }, beats: [{ pauseAfter: 1 }] }),
      ],
    });
    expect(perSceneSlotTarget.scenes[0]?.captions?.target).toBe("slot-a");

    // 4. Explicit hideWhenEmpty: false paired with fit: "hug" (same level or inherited fit: "hug" into explicit scene hideWhenEmpty: false)
    expectInvalidValue(() =>
      storyboard({
        captions: { mode: "slot", target: "cap-slot", fit: "hug", hideWhenEmpty: false },
        scenes: [{ pageId: "p1", beats: [] }],
      }),
    );
    expectInvalidValue(() =>
      storyboard({
        captions: { mode: "slot", target: "cap-slot", fit: "hug" },
        scenes: [{ pageId: "p1", captions: { hideWhenEmpty: false }, beats: [] }],
      }),
    );
    // Scene switching to fit: "hug" under a storyboard with fit: "fixed", hideWhenEmpty: false is valid (effective hideWhenEmpty becomes true)
    const hugSwitchOverride = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed", hideWhenEmpty: false },
      scenes: [
        scene({
          pageId: "p1",
          captions: { fit: "hug" },
          beats: [{ pauseAfter: 1 }],
        }),
      ],
    });
    expect(hugSwitchOverride.scenes[0]?.captions?.fit).toBe("hug");
    const hugExplicitTrue = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed", hideWhenEmpty: false },
      scenes: [
        scene({
          pageId: "p1",
          captions: { fit: "hug", hideWhenEmpty: true },
          beats: [{ pauseAfter: 1 }],
        }),
      ],
    });
    expect(hugExplicitTrue.scenes[0]?.captions?.fit).toBe("hug");

    // 5. Removed caption keys (style, outerBar, safeZone) rejected as unknown / invalid values
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        {
          captions: { mode: "slot", target: "cap-slot", style: { fontSize: 16 } },
          scenes: [],
        },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        {
          captions: { mode: "outerBar" },
          scenes: [],
        },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        {
          captions: { mode: "safeZone" },
          scenes: [],
        },
      ]),
    );

    // Duplicate beat.id across scenes
    expectInvalidValue(() =>
      storyboard({
        scenes: [
          { pageId: "p1", beats: [{ id: "dup" }] },
          { pageId: "p2", beats: [{ id: "dup" }] },
        ],
      }),
    );

    // Cyclic object input
    const cyclic: Record<string, unknown> = { pageId: "p1", beats: [] };
    cyclic.transition = cyclic;
    expectInvalidValue(() => Reflect.apply(scene, undefined, [cyclic]));

    // Prototype-chain key injection must be ignored / rejected
    const proto: unknown = Object.getPrototypeOf({});
    if (typeof proto === "object" && proto !== null) {
      Reflect.defineProperty(proto, "pageId", {
        value: "polluted",
        configurable: true,
        writable: true,
      });
      try {
        expectInvalidValue(() => Reflect.apply(scene, undefined, [{ beats: [] }]));
      } finally {
        Reflect.deleteProperty(proto, "pageId");
      }
    }
  });
});
