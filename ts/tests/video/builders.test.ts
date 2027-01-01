import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../../src/errors.js";
import * as builders from "../../src/video/builders.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";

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

describe("storyboard DSL, frozen target namespace, and canonical selectors (Scenarios 6 & 8)", () => {
  it("exposes a frozen 30-method target namespace with zero flat *Target exports and canonical selector shapes", () => {
    expect(Object.isFrozen(target)).toBe(true);
    expect(Object.keys(target)).toHaveLength(30);
    expect(Object.keys(builders).filter((k) => k.endsWith("Target"))).toEqual([]);

    const selectors = [
      target.node("hero"),
      target.span("kpi-rev"),
      target.chartRole("rev", "data"),
      target.bar("rev", "Q4", "shape"),
      target.groupedBar("grp", { category: 0, series: "North" }),
      target.stackedSegment("stk", { category: "FY26", series: 1 }, "label"),
      target.stackCategory("stk", 2, "stroke"),
      target.bridgeStep("brg", "FX"),
      target.series("lines", "Base"),
      target.range("ff", 0),
      target.xyPoint("scat", { series: "Peers", point: "Acme" }),
      target.slice("pie", "Cloud"),
      target.donutCenter("don", "label"),
      target.tile("tm", "SaaS"),
      target.tile("gtm", { group: "EMEA", item: 0 }),
      target.treemapGroup("gtm", "APAC"),
      target.sankeyStage("sk", 1),
      target.sankeyNode("sk", "rev_id"),
      target.sankeyNode("sk", { label: "Operating Profit" }),
      target.sankeyLink("sk", { sourceId: "a", targetId: "b" }),
      target.sankeyPath("sk", ["a", { label: "Operating Profit" }]),
      target.mark("rev", 0),
      target.mark("rev", { kind: "growthArrow", index: 0 }, "stroke"),
      target.mark("rev", { kind: "referenceLine" }),
      target.mark("rev", { label: "Target", kind: "callout" }),
      target.tableHeaderRow("tbl", 0),
      target.tableBodyRow("tbl", "EBITDA"),
      target.tableColumn("tbl", "FY26E"),
      target.tableCell("tbl", { row: "EBITDA", column: "FY26E" }),
      target.tableCell("tbl", { section: "header", row: 0, column: 1 }),
      target.listItem("lst", 2),
      target.diagramAnchor("diag", "core"),
      target.diagramConnector("diag", 0),
      target.diagramConnector("diag", { fromAnchor: "a", toAnchor: "b" }),
      target.diagramConnector("diag", { fromAnchor: "hub" }),
      target.diagramBusBranch("diag", { fromAnchor: "hub" }, "leaf-1"),
      target.diagramConnectorLabel("diag", {
        connector: { fromAnchor: "hub" },
        branch: 0,
        label: { elementId: "lbl-1" },
      }),
      target.diagramConnectorLabel("diag", {
        connector: 0,
        label: 0,
      }),
    ];

    expect(selectors).toHaveLength(38);
    for (const sel of selectors) {
      expect(Object.isFrozen(sel)).toBe(true);
    }

    expect(target.tableCell("tbl", { row: "EBITDA", column: "FY26E" })).toEqual({
      type: "tableCell",
      id: "tbl",
      row: "EBITDA",
      column: "FY26E",
    });
    expect(target.tableCell("tbl", { section: "header", row: 0, column: 1 })).toEqual({
      type: "tableCell",
      id: "tbl",
      section: "header",
      row: 0,
      column: 1,
    });
    expect(target.diagramAnchor("diag", "core")).toEqual({
      type: "diagramAnchor",
      id: "diag",
      anchor: "core",
    });

    expect(target.node("hero")).toEqual({ type: "node", id: "hero" });
    expect(target.mark("rev", { kind: "growthArrow", index: 0 }, "stroke")).toEqual({
      type: "chart",
      id: "rev",
      target: {
        kind: "mark",
        mark: { kind: "growthArrow", index: 0 },
      },
      part: "stroke",
    });
    expect(target.sankeyNode("sk", "rev_id")).toEqual({
      type: "chart",
      id: "sk",
      target: { kind: "sankeyNode", node: { nodeId: "rev_id" } },
    });
    expect(target.diagramConnector("diag", { fromAnchor: "a", toAnchor: "b" })).toEqual({
      type: "diagramConnector",
      id: "diag",
      connector: { fromAnchor: "a", toAnchor: "b" },
    });
    expect(target.diagramConnector("diag", { fromAnchor: "hub" })).toEqual({
      type: "diagramConnector",
      id: "diag",
      connector: { fromAnchor: "hub" },
    });
    expect(
      target.diagramConnectorLabel("diag", {
        connector: 0,
        label: { elementId: "lbl-1" },
      }),
    ).toEqual({
      type: "diagramConnectorLabel",
      id: "diag",
      connector: 0,
      label: { elementId: "lbl-1" },
    });
  });

  it("constructs canonical frozen StoryboardSpec with transition shorthands and all 7 Increment-1 actions", () => {
    const sb = storyboard({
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
          beats: [
            beat({
              id: "b1",
              caption: "Intro\ncaption",
              audioFile: "audio/b1.wav",
              pauseAfter: 0.4,
              actions: [
                { effect: "reveal", target: target.node("hero"), from: "up" },
                { effect: "revealRows", target: target.node("tbl"), includeHeader: false },
                { effect: "draw", target: target.series("lines", 0), staggerSec: 0.12 },
                { effect: "draw", target: target.node("diag"), durationSec: 0.6 },
                { effect: "revealChart", target: target.node("bars"), order: "category" },
                { effect: "revealChart", target: target.node("bridge"), staggerSec: 0.08 },
                {
                  effect: "highlight",
                  target: target.bar("bars", 0),
                  dimOpacity: 0.2,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.node("hero"),
                  dimOpacity: 0.25,
                  padding: 6,
                  radius: 8,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  rect: { x: 20, y: 40, width: 120, height: 60 },
                  padding: 0,
                  radius: 4,
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  rect: { x: 10, y: 20, width: 100, height: 50 },
                  strokeColor: "#0F766E",
                  strokeWidth: 2.5,
                  padding: 8,
                  radius: 4,
                  until: "sceneEnd",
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

  it("rejects every removed action and removed knob strictly with INVALID_VALUE (Scenario 6)", () => {
    const removedActions: readonly Record<string, unknown>[] = [
      { effect: "focusRow", target: target.tableBodyRow("tbl", 0) },
      { effect: "typewriter", target: target.node("title") },
      { effect: "popIn", target: target.node("badge") },
      { effect: "pulse", target: target.node("badge") },
      { effect: "kenBurns", target: target.node("photo") },
      { effect: "wipe", target: target.node("panel") },
      { effect: "drawLine", target: target.series("lines", 0) },
      { effect: "drawConnector", target: target.node("diag") },
      { effect: "growBars", target: target.node("bars") },
      { effect: "stepBridge", target: target.node("bridge") },
    ];
    for (const action of removedActions) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [action] }]));
      expectInvalidValue(() =>
        Reflect.apply(scene, undefined, [{ pageId: "p1", beats: [{ actions: [action] }] }]),
      );
      expectInvalidValue(() =>
        Reflect.apply(storyboard, undefined, [
          { scenes: [{ pageId: "p1", beats: [{ actions: [action] }] }] },
        ]),
      );
    }

    const removedKnobActions: readonly Record<string, unknown>[] = [
      { effect: "reveal", target: target.node("hero"), distancePt: 10 },
      { effect: "revealRows", target: target.node("tbl"), distancePt: 8 },
      { effect: "revealRows", target: target.node("lst"), groupSubtrees: true },
      { effect: "draw", target: target.node("diag"), includeLabels: true },
      { effect: "draw", target: target.series("lines", 0), mode: "sequential" },
      { effect: "draw", target: target.series("lines", 0), arrowhead: "lateFade" },
      { effect: "draw", target: target.series("lines", 0), markers: "alongStroke" },
      { effect: "highlight", target: target.bar("bars", 0), rampInSec: 0.2 },
      { effect: "highlight", target: target.bar("bars", 0), releaseDurationSec: 0.25 },
      { effect: "emphasisBox", target: target.node("hero"), rampInSec: 0.2 },
      { effect: "emphasisBox", target: target.node("hero"), releaseDurationSec: 0.25 },
      { effect: "emphasisBox", target: target.node("hero"), pulse: false },
      { effect: "emphasisBox", target: target.node("hero"), strokeStyle: "dashed" },
      { effect: "revealChart", target: target.node("bars"), unknownKey: true },
      { effect: "revealChart", target: target.node("bars"), order: "row" },
      { effect: "revealChart", target: target.node("bars"), durationSec: 0 },
      { effect: "revealChart", target: target.node("bars"), durationSec: Number.NaN },
      { effect: "revealChart", target: target.node("bars"), staggerSec: -0.1 },
      { effect: "revealChart", target: target.node("bars"), delaySec: Number.POSITIVE_INFINITY },
    ];
    for (const action of removedKnobActions) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [action] }]));
      expectInvalidValue(() =>
        Reflect.apply(storyboard, undefined, [
          { scenes: [{ pageId: "p1", beats: [{ actions: [action] }] }] },
        ]),
      );
    }
  });

  it("rejects legacy { by } sub-selectors, bare JSON sankeyNode strings, and conflicting keys (Scenario 8)", () => {
    const badSelectors: readonly unknown[] = [
      // Legacy { by } wrappers
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: { by: "index", index: 0 } },
      },
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: { by: "kindIndex", kind: "growthArrow", index: 0 } },
      },
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: { by: "label", label: "Target" } },
      },
      {
        type: "chart",
        id: "sk",
        target: { kind: "sankeyNode", node: { by: "id", nodeId: "rev_id" } },
      },
      {
        type: "chart",
        id: "sk",
        target: { kind: "sankeyNode", node: { by: "label", label: "EBITDA" } },
      },
      {
        type: "diagramConnector",
        id: "diag",
        connector: { by: "index", index: 0 },
      },
      {
        type: "diagramConnector",
        id: "diag",
        connector: { by: "edge", fromAnchor: "a", toAnchor: "b" },
      },
      {
        type: "diagramConnector",
        id: "diag",
        connector: { by: "bus", fromAnchor: "hub" },
      },
      {
        type: "diagramConnectorLabel",
        id: "diag",
        connector: 0,
        label: { by: "index", index: 0 },
      },
      {
        type: "diagramConnectorLabel",
        id: "diag",
        connector: 0,
        label: { by: "elementId", elementId: "lbl-1" },
      },
      // Bare string in canonical JSON sankeyNode.node (only target.sankeyNode lowers strings)
      {
        type: "chart",
        id: "sk",
        target: { kind: "sankeyNode", node: "rev_id" },
      },
      // Conflicting keys
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: { label: "Target", index: 0 } },
      },
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: { label: "Target", kind: "callout", index: 0 } },
      },
      {
        type: "chart",
        id: "sk",
        target: { kind: "sankeyNode", node: { nodeId: "a", label: "A" } },
      },
      {
        type: "diagramConnectorLabel",
        id: "diag",
        connector: 0,
        label: { elementId: "lbl-1", index: 0 },
      },
      // Empty sub-selector objects
      {
        type: "chart",
        id: "rev",
        target: { kind: "mark", mark: {} },
      },
      {
        type: "chart",
        id: "sk",
        target: { kind: "sankeyNode", node: {} },
      },
      {
        type: "diagramConnector",
        id: "diag",
        connector: {},
      },
      {
        type: "diagramConnectorLabel",
        id: "diag",
        connector: 0,
        label: {},
      },
    ];

    for (const badSel of badSelectors) {
      expectInvalidValue(() =>
        Reflect.apply(storyboard, undefined, [
          {
            scenes: [
              {
                pageId: "p1",
                beats: [{ actions: [{ effect: "reveal", target: badSel }] }],
              },
            ],
          },
        ]),
      );
    }

    // Valid canonical JSON sub-selectors normalize cleanly through storyboard()
    const canonicalSb = storyboard({
      scenes: [
        {
          pageId: "p1",
          beats: [
            {
              actions: [
                {
                  effect: "reveal",
                  target: { type: "chart", id: "rev", target: { kind: "mark", mark: 0 } },
                },
                {
                  effect: "reveal",
                  target: {
                    type: "chart",
                    id: "rev",
                    target: { kind: "mark", mark: { kind: "growthArrow", index: 0 } },
                  },
                },
                {
                  effect: "reveal",
                  target: {
                    type: "chart",
                    id: "rev",
                    target: { kind: "mark", mark: { label: "Target", kind: "callout" } },
                  },
                },
                {
                  effect: "reveal",
                  target: {
                    type: "chart",
                    id: "sk",
                    target: { kind: "sankeyNode", node: { nodeId: "rev_a" } },
                  },
                },
                {
                  effect: "reveal",
                  target: {
                    type: "chart",
                    id: "sk",
                    target: { kind: "sankeyNode", node: { label: "EBITDA" } },
                  },
                },
                {
                  effect: "draw",
                  target: {
                    type: "diagramConnector",
                    id: "diag",
                    connector: { fromAnchor: "a", toAnchor: "b" },
                  },
                },
                {
                  effect: "draw",
                  target: {
                    type: "diagramConnector",
                    id: "diag",
                    connector: { fromAnchor: "hub" },
                  },
                },
                {
                  effect: "reveal",
                  target: {
                    type: "diagramConnectorLabel",
                    id: "diag",
                    connector: 0,
                    label: { elementId: "lbl-1" },
                  },
                },
              ],
            },
          ],
        },
      ],
    });
    expect(canonicalSb.scenes[0]?.beats[0]?.actions).toHaveLength(8);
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
      Reflect.apply(target.groupedBar, undefined, ["c", { category: 0, series: 0, extra: 1 }]),
    );

    // Non-finite numbers and f32 overflow
    expectInvalidValue(() => beat({ durationSec: Number.NaN }));
    expectInvalidValue(() => beat({ pauseAfter: Number.POSITIVE_INFINITY }));
    expectInvalidValue(() => beat({ durationSec: 1e300 }));
    expectInvalidValue(() => storyboard({ targetDurationSec: 0, scenes: [] }));
    expectInvalidValue(() => storyboard({ defaults: { dimOpacity: 1 }, scenes: [] }));
    expectInvalidValue(() => storyboard({ defaults: { emphasisColor: "not-hex" }, scenes: [] }));

    // Negative / non-integer indices
    expectInvalidValue(() => target.bar("rev", -1));
    expectInvalidValue(() => target.bar("rev", 1.5));
    expectInvalidValue(() => target.mark("rev", -1));
    expectInvalidValue(() => target.diagramConnector("d", 0.25));

    // Malformed emphasisBox (both target & rect, neither, or non-positive rect)
    expectInvalidValue(() =>
      beat({
        actions: [
          {
            effect: "emphasisBox",
            target: target.node("a"),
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

    // Removed `captions`, `voice`, `pronunciations`, and `say` keys fail fast with INVALID_VALUE (Scenario 1)
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [{ captions: { mode: "sidecar" }, scenes: [] }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        { captions: { mode: "slot", target: "cap-slot" }, scenes: [] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(scene, undefined, [{ pageId: "p1", captions: { mode: "none" }, beats: [] }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        { voice: { provider: "gemini", voiceId: "Kore" }, scenes: [] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        { pronunciations: { FY26E: "fiscal year twenty six" }, scenes: [] },
      ]),
    );
    expectInvalidValue(() => Reflect.apply(beat, undefined, [{ say: "spoken override" }]));
    expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        { scenes: [{ pageId: "p1", beats: [{ id: "b0", say: "spoken override" }] }] },
      ]),
    );

    // Mutually exclusive `audioFile` and `durationSec` on one BeatSpec fail fast upfront (Scenario 2)
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [{ id: "b0", audioFile: "a.wav", durationSec: 1.5 }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [{ id: "b0", audioFile: "a.wav", durationSec: 0 }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(scene, undefined, [
        { pageId: "p1", beats: [{ id: "b0", audioFile: "a.wav", durationSec: 2.0 }] },
      ]),
    );
    expectInvalidValue(() =>
      builders.normalizeStoryboardSpec({
        scenes: [{ pageId: "p1", beats: [{ id: "b0", audioFile: "a.wav", durationSec: 1.0 }] }],
      }),
    );
    // Explicit undefined on the other field remains allowed
    expect(beat({ id: "only-audio", audioFile: "a.wav", durationSec: undefined })).toEqual({
      id: "only-audio",
      audioFile: "a.wav",
    });
    expect(beat({ id: "only-dur", audioFile: undefined, durationSec: 1.5 })).toEqual({
      id: "only-dur",
      durationSec: 1.5,
    });

    // Malformed highlight actions (both/neither target & rect, non-positive rect, padding/radius on sub-targets, negative padding/radius)
    const invalidHighlightActions: readonly unknown[] = [
      { effect: "highlight" },
      {
        effect: "highlight",
        target: target.node("a"),
        rect: { x: 0, y: 0, width: 10, height: 10 },
      },
      { effect: "highlight", rect: { x: 0, y: 0, width: 0, height: 10 } },
      { effect: "highlight", rect: { x: 0, y: 0, width: 10, height: -5 } },
      { effect: "highlight", target: target.node("a"), padding: -1 },
      { effect: "highlight", target: target.node("a"), radius: -0.5 },
      { effect: "highlight", target: target.node("a"), padding: Number.NaN },
      { effect: "highlight", target: target.bar("bars", 0), padding: 4 },
      { effect: "highlight", target: target.bar("bars", 0), radius: 4 },
      { effect: "highlight", target: target.tableBodyRow("tbl", 0), padding: 0 },
      { effect: "highlight", target: target.listItem("lst", 0), radius: 0 },
    ];
    for (const badHighlight of invalidHighlightActions) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [badHighlight] }]));
    }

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

  it("normalizes and strictly validates the 7th zoom camera action (Scenario 5)", () => {
    const validTargetZoom = beat({
      id: "b-zoom-node",
      caption: "Zooming into chart",
      actions: [
        {
          effect: "zoom",
          target: target.node("rev-chart"),
          paddingPt: -0,
          maxZoom: 4,
          until: "sceneEnd",
          delaySec: -0,
          durationSec: 0.75,
        },
      ],
    });
    expect(Object.isFrozen(validTargetZoom)).toBe(true);
    expect(validTargetZoom.actions?.[0]).toEqual({
      effect: "zoom",
      target: { type: "node", id: "rev-chart" },
      paddingPt: 0,
      maxZoom: 4,
      until: "sceneEnd",
      delaySec: 0,
      durationSec: 0.75,
    });
    const zAct = validTargetZoom.actions?.[0];
    if (zAct?.effect === "zoom") {
      expect(Object.is(zAct.paddingPt, 0)).toBe(true);
      expect(Object.is(zAct.delaySec, 0)).toBe(true);
    }

    const validRectZoom = beat({
      actions: [
        {
          effect: "zoom",
          rect: { x: -0, y: 12, width: 320, height: 180 },
          maxZoom: 64,
        },
      ],
    });
    expect(validRectZoom.actions?.[0]).toEqual({
      effect: "zoom",
      rect: { x: 0, y: 12, width: 320, height: 180 },
      maxZoom: 64,
    });

    const invalidZoomActions: readonly unknown[] = [
      // Unknown keys including releaseDurationSec
      { effect: "zoom", target: target.node("a"), releaseDurationSec: 0.3 },
      { effect: "zoom", target: target.node("a"), extra: true },
      // Neither or both of target / rect
      { effect: "zoom" },
      { effect: "zoom", target: target.node("a"), rect: { x: 0, y: 0, width: 100, height: 100 } },
      // Negative / non-finite paddingPt
      { effect: "zoom", target: target.node("a"), paddingPt: -1 },
      { effect: "zoom", target: target.node("a"), paddingPt: Number.NaN },
      // maxZoom <= 1 or > 64 or non-finite
      { effect: "zoom", target: target.node("a"), maxZoom: 1 },
      { effect: "zoom", target: target.node("a"), maxZoom: 0.5 },
      { effect: "zoom", target: target.node("a"), maxZoom: 1 + 1e-12 },
      { effect: "zoom", target: target.node("a"), maxZoom: 64.1 },
      { effect: "zoom", target: target.node("a"), maxZoom: Number.POSITIVE_INFINITY },
      // Negative durationSec / negative delaySec (zoom allows durationSec === 0 for instant cuts)
      { effect: "zoom", target: target.node("a"), durationSec: -0.5 },
      { effect: "zoom", target: target.node("a"), durationSec: Number.NaN },
      { effect: "zoom", target: target.node("a"), delaySec: -0.1 },
      // Invalid until
      { effect: "zoom", target: target.node("a"), until: "forever" },
      // Negative rect.x / rect.y (distinct from emphasisBox), non-positive width/height, unknown rect key
      { effect: "zoom", rect: { x: -1, y: 0, width: 100, height: 100 } },
      { effect: "zoom", rect: { x: 0, y: -0.5, width: 100, height: 100 } },
      { effect: "zoom", rect: { x: 0, y: 0, width: 0, height: 100 } },
      { effect: "zoom", rect: { x: 0, y: 0, width: 100, height: -5 } },
      { effect: "zoom", rect: { x: 0, y: 0, width: Number.NaN, height: 100 } },
      { effect: "zoom", rect: { x: 0, y: 0, width: 100, height: 100, extra: 1 } },
    ];
    for (const badAction of invalidZoomActions) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [badAction] }]));
    }
  });

  it("validates Track 2 fractional timing (at/untilAt), multi-target targets[], emphasisBox styles/wash, and tableCell/diagramAnchor builders", () => {
    const validSb = storyboard({
      defaults: {
        emphasisColor: "#1B6B63",
        emphasisWashColor: "#F5C54259",
      },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            beat({
              id: "b-t2",
              caption: "Precision focus",
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.tableCell("tbl", { row: "EBITDA", column: 0 }),
                    target.tableCell("tbl", { row: "EBITDA", column: "FY26E" }),
                  ],
                  at: 0,
                  untilAt: 0.5,
                  dimOpacity: 0.3,
                },
                {
                  effect: "highlight",
                  targets: [target.node("card-a"), target.node("card-b")],
                  padding: 4,
                  radius: 6,
                  at: 0.5,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.span("kpi-rev"),
                  padding: 1.5,
                  radius: 2,
                  at: 0,
                  untilAt: 0.4,
                },
                {
                  effect: "highlight",
                  targets: [target.node("card-a"), target.span("kpi-rev")],
                  padding: 3,
                  radius: 4,
                  at: 0.4,
                  until: "nextBeat",
                },
                {
                  effect: "emphasisBox",
                  target: target.span("kpi-rev"),
                  style: "wash",
                  fillColor: "#F5C54259",
                  at: 0.1,
                  untilAt: 0.9,
                },
                {
                  effect: "zoom",
                  target: target.span("kpi-rev"),
                  paddingPt: 8,
                },
                {
                  effect: "emphasisBox",
                  target: target.tableCell("tbl", { row: 0, column: 1 }),
                  style: "box",
                  strokeColor: "#1B6B63",
                  fillColor: "#F5C54240",
                  fillBlend: "multiply",
                  durationSec: 0.4,
                  at: 0.2,
                  untilAt: 0.8,
                },
                {
                  effect: "emphasisBox",
                  target: target.diagramAnchor("diag", "core"),
                  style: "underline",
                  strokeColor: "#8F2D2A",
                  strokeWidth: 2,
                },
                {
                  effect: "emphasisBox",
                  target: target.node("quote"),
                  style: "wash",
                  fillColor: "#F5C54259",
                  fillBlend: "auto",
                  at: 0.1,
                  untilAt: 0.9,
                },
                {
                  effect: "zoom",
                  targets: [
                    target.diagramAnchor("diag", "core"),
                    target.diagramAnchor("diag", "gridos"),
                  ],
                  paddingPt: 12,
                },
              ],
            }),
          ],
        }),
      ],
    });
    expect(Object.isFrozen(validSb)).toBe(true);
    expect(validSb.defaults?.emphasisWashColor).toBe("#F5C54259");

    // Invalid Track 2 defaults & target builders
    expectInvalidValue(() => storyboard({ defaults: { emphasisWashColor: "yellow" }, scenes: [] }));
    expectInvalidValue(() =>
      Reflect.apply(target.tableCell, undefined, ["tbl", { row: 0, column: 0, section: "footer" }]),
    );
    expectInvalidValue(() =>
      Reflect.apply(target.tableCell, undefined, ["tbl", { row: -1, column: 0 }]),
    );
    expectInvalidValue(() => target.diagramAnchor("diag", ""));
    expectInvalidValue(() => target.span(""));
    expectInvalidValue(() => Reflect.apply(target.span, undefined, [123]));

    // Invalid fractional timing, targets[] exclusivity, padding/radius on mixed targets, and emphasisBox styles (Scenarios 2 & 4)
    const invalidTrack2Actions: readonly unknown[] = [
      // highlight fractional timing errors
      { effect: "highlight", target: target.node("a"), at: 0.2, delaySec: 0.1 },
      { effect: "highlight", target: target.node("a"), untilAt: 0.5, until: "nextBeat" },
      { effect: "highlight", target: target.node("a"), untilAt: 0.5, delaySec: 0.1 },
      { effect: "highlight", target: target.node("a"), at: 0.5, untilAt: 0.5 },
      { effect: "highlight", target: target.node("a"), at: 0.7, untilAt: 0.4 },
      { effect: "highlight", target: target.node("a"), at: 1.0 },
      { effect: "highlight", target: target.node("a"), at: -0.1 },
      { effect: "highlight", target: target.node("a"), untilAt: 0 },
      { effect: "highlight", target: target.node("a"), untilAt: 1.1 },
      // emphasisBox fractional timing errors
      { effect: "emphasisBox", target: target.node("a"), at: 0.2, delaySec: 0 },
      { effect: "emphasisBox", target: target.node("a"), untilAt: 0.5, until: "sceneEnd" },
      { effect: "emphasisBox", target: target.node("a"), untilAt: 0.5, delaySec: 0 },
      { effect: "emphasisBox", target: target.node("a"), at: 0.6, untilAt: 0.6 },
      { effect: "emphasisBox", target: target.node("a"), at: 1.0 },
      { effect: "emphasisBox", target: target.node("a"), untilAt: 0 },
      // target / targets / rect mutual exclusivity
      {
        effect: "highlight",
        target: target.node("a"),
        targets: [target.node("b")],
      },
      {
        effect: "highlight",
        targets: [target.node("a")],
        rect: { x: 0, y: 0, width: 10, height: 10 },
      },
      {
        effect: "zoom",
        target: target.node("a"),
        targets: [target.node("b")],
      },
      {
        effect: "zoom",
        targets: [target.node("a")],
        rect: { x: 0, y: 0, width: 10, height: 10 },
      },
      // padding/radius rejected when targets[] contains any non-node/non-span selector
      {
        effect: "highlight",
        targets: [target.node("a"), target.diagramAnchor("diag", "core")],
        padding: 4,
      },
      {
        effect: "highlight",
        targets: [target.span("s1"), target.diagramAnchor("diag", "core")],
        padding: 4,
      },
      {
        effect: "highlight",
        targets: [target.tableCell("tbl", { row: 0, column: 0 })],
        radius: 4,
      },
      // emphasisBox style/color/blend/duration validation
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "underline",
        fillColor: "#F5C54259",
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "wash",
        strokeColor: "#1B6B63",
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "wash",
        strokeWidth: 2,
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "glow",
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "wash",
        fillBlend: "overlay",
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        style: "wash",
        fillColor: "not-a-hex",
      },
      {
        effect: "emphasisBox",
        target: target.node("a"),
        durationSec: 0,
      },
    ];
    for (const badAction of invalidTrack2Actions) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [badAction] }]));
    }
  });

  it("validates fractional at/untilAt timing on zoom identically to highlight and emphasisBox (Intra-beat Zoom Scenario 1)", () => {
    const validBeat = beat({
      id: "b-zoom-frac",
      caption: "Panning across wide exhibit",
      actions: [
        {
          effect: "zoom",
          rect: { x: 32, y: 80, width: 290, height: 252 },
          paddingPt: 10,
          at: -0,
          untilAt: 0.35,
          durationSec: 0.55,
        },
        {
          effect: "zoom",
          target: target.node("panel-b"),
          untilAt: 0.68,
        },
        {
          effect: "zoom",
          target: target.span("kpi-c"),
          at: 0.68,
          untilAt: 1,
        },
        {
          effect: "zoom",
          targets: [target.node("panel-a"), target.node("panel-b")],
          at: 0.75,
        },
      ],
    });
    expect(Object.isFrozen(validBeat)).toBe(true);
    expect(Object.isFrozen(validBeat.actions)).toBe(true);
    expect(validBeat.actions).toEqual([
      {
        effect: "zoom",
        rect: { x: 32, y: 80, width: 290, height: 252 },
        paddingPt: 10,
        at: 0,
        untilAt: 0.35,
        durationSec: 0.55,
      },
      {
        effect: "zoom",
        target: { type: "node", id: "panel-b" },
        untilAt: 0.68,
      },
      {
        effect: "zoom",
        target: { type: "span", id: "kpi-c" },
        at: 0.68,
        untilAt: 1,
      },
      {
        effect: "zoom",
        targets: [
          { type: "node", id: "panel-a" },
          { type: "node", id: "panel-b" },
        ],
        at: 0.75,
      },
    ]);
    const firstZoom = validBeat.actions?.[0];
    if (firstZoom?.effect === "zoom") {
      expect(Object.is(firstZoom.at, 0)).toBe(true);
    }

    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "sb-zoom-frac",
              actions: [
                {
                  effect: "zoom",
                  target: target.node("panel-a"),
                  at: -0,
                  untilAt: 0.5,
                },
                {
                  effect: "zoom",
                  target: target.node("panel-b"),
                  at: 0.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    expect(Object.isFrozen(validSb)).toBe(true);
    expect(Object.isFrozen(validSb.scenes[0]?.beats[0]?.actions?.[0])).toBe(true);
    const sbFirst = validSb.scenes[0]?.beats[0]?.actions?.[0];
    expect(sbFirst).toEqual({
      effect: "zoom",
      target: { type: "node", id: "panel-a" },
      at: 0,
      untilAt: 0.5,
    });
    if (sbFirst?.effect === "zoom") {
      expect(Object.is(sbFirst.at, 0)).toBe(true);
    }

    // Invalid zoom fractional timing: assert INVALID_VALUE and exact astPath parity with highlight/emphasisBox
    const invalidZoomCases: readonly {
      readonly action: Record<string, unknown>;
      readonly fieldSuffix?: string;
    }[] = [
      { action: { effect: "zoom", target: target.node("a"), at: 0.2, delaySec: 0 } },
      { action: { effect: "zoom", target: target.node("a"), at: 0, delaySec: 0.1 } },
      { action: { effect: "zoom", target: target.node("a"), untilAt: 0.5, until: "nextBeat" } },
      { action: { effect: "zoom", target: target.node("a"), untilAt: 0.5, until: "sceneEnd" } },
      { action: { effect: "zoom", target: target.node("a"), untilAt: 0.5, delaySec: 0 } },
      { action: { effect: "zoom", target: target.node("a"), at: 0.5, untilAt: 0.5 } },
      { action: { effect: "zoom", target: target.node("a"), at: 0.7, untilAt: 0.4 } },
      { action: { effect: "zoom", target: target.node("a"), at: -0.1 }, fieldSuffix: ".at" },
      { action: { effect: "zoom", target: target.node("a"), at: 1 }, fieldSuffix: ".at" },
      { action: { effect: "zoom", target: target.node("a"), at: 1.2 }, fieldSuffix: ".at" },
      { action: { effect: "zoom", target: target.node("a"), at: 1 - 1e-12 }, fieldSuffix: ".at" },
      { action: { effect: "zoom", target: target.node("a"), at: Number.NaN }, fieldSuffix: ".at" },
      { action: { effect: "zoom", target: target.node("a"), untilAt: 0 }, fieldSuffix: ".untilAt" },
      {
        action: { effect: "zoom", target: target.node("a"), untilAt: -0.2 },
        fieldSuffix: ".untilAt",
      },
      {
        action: { effect: "zoom", target: target.node("a"), untilAt: 1.01 },
        fieldSuffix: ".untilAt",
      },
      {
        action: { effect: "zoom", target: target.node("a"), untilAt: 1e-46 },
        fieldSuffix: ".untilAt",
      },
      {
        action: { effect: "zoom", target: target.node("a"), untilAt: Number.POSITIVE_INFINITY },
        fieldSuffix: ".untilAt",
      },
    ];

    for (const { action, fieldSuffix } of invalidZoomCases) {
      const suffix = fieldSuffix ?? "";
      const beatErr = expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [action] }]),
      );
      expect(beatErr.astPath).toBe(`beat.actions[0]${suffix}`);

      const sbErr = expectInvalidValue(() =>
        Reflect.apply(storyboard, undefined, [
          { scenes: [{ pageId: "p1", beats: [{ actions: [action] }] }] },
        ]),
      );
      expect(sbErr.astPath).toBe(`scenes[0].beats[0].actions[0]${suffix}`);

      // Exact astPath parity with highlight and emphasisBox
      const hlErr = expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [{ ...action, effect: "highlight" }] }]),
      );
      const ebErr = expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [{ ...action, effect: "emphasisBox" }] }]),
      );
      expect(beatErr.astPath).toBe(hlErr.astPath);
      expect(beatErr.astPath).toBe(ebErr.astPath);
    }
  });

  it("validates target.svgElement, draw fillMode/order, and svgElement highlight padding/radius (Scenario 7)", () => {
    const sel = target.svgElement("hero", "beacon-a");
    expect(Object.isFrozen(sel)).toBe(true);
    expect(sel).toEqual({ type: "svgElement", id: "hero", elementId: "beacon-a" });

    // Valid draw with fillMode & order + highlight with padding/radius on svgElement & mixed targets
    const validBeat = beat({
      actions: [
        {
          effect: "draw",
          target: target.node("hero"),
          fillMode: "traceThenFill",
          order: "sequential",
        },
        {
          effect: "draw",
          target: target.svgElement("hero", "coast"),
          fillMode: "fade",
          order: "parallel",
        },
        {
          effect: "highlight",
          targets: [target.node("title"), target.svgElement("hero", "beacon-a")],
          padding: 6,
          radius: 4,
        },
      ],
    });
    expect(validBeat.actions).toHaveLength(3);

    // Invalid svgElement selectors and draw options fail fast with INVALID_VALUE
    expectInvalidValue(() => target.svgElement("", "beacon-a"));
    expectInvalidValue(() => target.svgElement("hero", ""));
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        {
          actions: [
            { effect: "reveal", target: { type: "svgElement", id: "hero", elementId: "" } },
          ],
        },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        {
          actions: [
            {
              effect: "reveal",
              target: { type: "svgElement", id: "hero", elementId: "a", extra: 1 },
            },
          ],
        },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        { actions: [{ effect: "draw", target: target.node("hero"), fillMode: "invalid" }] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        { actions: [{ effect: "draw", target: target.node("hero"), order: "random" }] },
      ]),
    );
  });

  it("validates zoom durationSec: 0, target.sankeyPath, and multi-target targets[] on all 4 entrance actions (Scenarios 2, 3, 5)", () => {
    // 1. zoom durationSec: 0 and -0 normalize cleanly to +0; negative/non-finite still fail
    const instantZoomBeat = beat({
      actions: [
        { effect: "zoom", target: target.node("panel"), durationSec: 0, until: "sceneEnd" },
        { effect: "zoom", target: target.node("panel"), durationSec: -0, at: 0.5 },
      ],
    });
    expect(instantZoomBeat.actions).toEqual([
      { effect: "zoom", target: { type: "node", id: "panel" }, durationSec: 0, until: "sceneEnd" },
      { effect: "zoom", target: { type: "node", id: "panel" }, durationSec: 0, at: 0.5 },
    ]);
    const z1 = instantZoomBeat.actions?.[1];
    if (z1?.effect === "zoom") {
      expect(Object.is(z1.durationSec, 0)).toBe(true);
    }
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        { actions: [{ effect: "zoom", target: target.node("panel"), durationSec: -0.01 }] },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        {
          actions: [
            { effect: "zoom", target: target.node("panel"), durationSec: Number.POSITIVE_INFINITY },
          ],
        },
      ]),
    );

    // 2. target.sankeyPath normalizes string IDs, { nodeId }, and { label } and deep-freezes output
    const sp = target.sankeyPath("sk", ["rev", { nodeId: "gp" }, { label: "Adj. EBITDA" }]);
    expect(Object.isFrozen(sp)).toBe(true);
    expect(Object.isFrozen(sp.nodes)).toBe(true);
    expect(Object.isFrozen(sp.nodes[0])).toBe(true);
    expect(sp).toEqual({
      type: "sankeyPath",
      id: "sk",
      nodes: [{ nodeId: "rev" }, { nodeId: "gp" }, { label: "Adj. EBITDA" }],
    });

    // Canonical raw JSON round-trip succeeds for SankeyNodeSelector[]
    const rawPathBeat = beat({
      actions: [
        {
          effect: "highlight",
          target: { type: "sankeyPath", id: "sk", nodes: [{ nodeId: "rev" }, { label: "GP" }] },
        },
      ],
    });
    expect(rawPathBeat.actions?.[0]).toEqual({
      effect: "highlight",
      target: { type: "sankeyPath", id: "sk", nodes: [{ nodeId: "rev" }, { label: "GP" }] },
    });

    // target.sankeyPath builder error cases
    expectInvalidValue(() => target.sankeyPath("", ["a", "b"]));
    expectInvalidValue(() => target.sankeyPath("   ", ["a", "b"]));
    expectInvalidValue(() => target.sankeyPath("sk", []));
    expectInvalidValue(() => target.sankeyPath("sk", ["only-one"]));
    expectInvalidValue(() => target.sankeyPath("sk", ["a", ""]));
    expectInvalidValue(() => target.sankeyPath("sk", ["a", "   "]));
    expectInvalidValue(() =>
      Reflect.apply(target.sankeyPath, undefined, ["sk", ["a", { nodeId: "b", label: "B" }]]),
    );
    expectInvalidValue(() =>
      Reflect.apply(target.sankeyPath, undefined, ["sk", ["a", { extra: 1 }]]),
    );
    // Sparse array hole rejected
    const sparseNodes: string[] = [];
    sparseNodes[0] = "a";
    sparseNodes.length = 2;
    expectInvalidValue(() => target.sankeyPath("sk", sparseNodes));

    // Canonical raw JSON rejects bare strings, < 2 nodes, sparse holes, and extra keys
    const invalidRawSankeyPaths: readonly unknown[] = [
      { type: "sankeyPath", id: "sk", nodes: ["rev", "gp"] },
      { type: "sankeyPath", id: "sk", nodes: [{ nodeId: "rev" }] },
      { type: "sankeyPath", id: "sk", nodes: [] },
      { type: "sankeyPath", id: "sk", nodes: sparseNodes },
      { type: "sankeyPath", id: "sk", nodes: [{ nodeId: "rev" }, { nodeId: "gp" }], extra: 1 },
      { type: "sankeyPath", id: "sk", nodes: [{ nodeId: "rev" }, { nodeId: "gp", label: "GP" }] },
    ];
    for (const badPath of invalidRawSankeyPaths) {
      expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [{ effect: "highlight", target: badPath }] }]),
      );
    }

    // highlight padding/radius still rejected on sankeyPath
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        {
          actions: [
            { effect: "highlight", target: target.sankeyPath("sk", ["a", "b"]), padding: 4 },
          ],
        },
      ]),
    );
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        {
          actions: [
            {
              effect: "highlight",
              targets: [target.node("card"), target.sankeyPath("sk", ["a", "b"])],
              radius: 4,
            },
          ],
        },
      ]),
    );

    // 3. All 4 entrance actions accept targets[] and reveal accepts non-negative staggerSec
    const multiEntranceBeat = beat({
      actions: [
        {
          effect: "reveal",
          targets: [target.node("k1"), target.node("k2")],
          from: "up",
          staggerSec: -0,
          durationSec: 0.4,
        },
        {
          effect: "reveal",
          targets: [target.node("k3"), target.node("k4")],
          staggerSec: 0.15,
        },
        {
          effect: "revealRows",
          targets: [target.tableBodyRow("tbl", 0), target.tableBodyRow("tbl", 1)],
          staggerSec: 0.08,
        },
        {
          effect: "revealChart",
          targets: [target.sankeyPath("sk", ["gp", "rd"]), target.sankeyPath("sk", ["gp", "sga"])],
          staggerSec: 0,
        },
        {
          effect: "draw",
          targets: [target.node("divider"), target.svgElement("art", "ring")],
          staggerSec: 0.12,
        },
        // Empty targets[] is normalized by builders and deferred to resolver (INCOMPATIBLE_ACTION_TARGET)
        { effect: "reveal", targets: [] },
        { effect: "revealRows", targets: [] },
        { effect: "revealChart", targets: [] },
        { effect: "draw", targets: [] },
      ],
    });
    expect(multiEntranceBeat.actions).toHaveLength(9);
    const rev0 = multiEntranceBeat.actions?.[0];
    if (rev0?.effect === "reveal") {
      expect(Object.is(rev0.staggerSec, 0)).toBe(true);
    }

    // Mutual exclusivity (both target & targets, or neither), sparse targets[], and negative reveal.staggerSec
    const sparseTargets: unknown[] = [];
    sparseTargets[0] = target.node("a");
    sparseTargets.length = 2;
    for (const effect of ["reveal", "revealRows", "revealChart", "draw"] as const) {
      expectInvalidValue(() => Reflect.apply(beat, undefined, [{ actions: [{ effect }] }]));
      expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [
          {
            actions: [
              {
                effect,
                target: target.node("a"),
                targets: [target.node("b")],
              },
            ],
          },
        ]),
      );
      expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [{ effect, targets: sparseTargets }] }]),
      );
      expectInvalidValue(() =>
        Reflect.apply(beat, undefined, [{ actions: [{ effect, targets: "not-an-array" }] }]),
      );
    }
    expectInvalidValue(() =>
      Reflect.apply(beat, undefined, [
        { actions: [{ effect: "reveal", target: target.node("a"), staggerSec: -0.1 }] },
      ]),
    );
  });

  it("validates, normalizes, and deep-freezes StoryboardSpec.music", () => {
    const sb = storyboard({
      music: {
        file: "bed.mp3",
        volumeDb: -16,
        duckDb: -12,
        fadeInSec: 0.4,
        fadeOutSec: 1.2,
        loop: false,
        startOffsetSec: 2,
        duckAttackSec: 0.2,
        duckReleaseSec: 0.5,
        duckHoldSec: 0.8,
      },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "b0", durationSec: 1 })] })],
    });

    expect(sb.music).toEqual({
      file: "bed.mp3",
      volumeDb: -16,
      duckDb: -12,
      fadeInSec: 0.4,
      fadeOutSec: 1.2,
      loop: false,
      startOffsetSec: 2,
      duckAttackSec: 0.2,
      duckReleaseSec: 0.5,
      duckHoldSec: 0.8,
    });
    expect(Object.isFrozen(sb)).toBe(true);
    expect(Object.isFrozen(sb.music)).toBe(true);

    // -0 normalization and boundary values
    const boundarySb = storyboard({
      music: {
        file: "ambient.wav",
        volumeDb: -0,
        duckDb: -0,
        fadeInSec: -0,
        fadeOutSec: -0,
        startOffsetSec: -0,
        duckAttackSec: -0,
        duckReleaseSec: -0,
        duckHoldSec: -0,
        loop: true,
      },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "b0", durationSec: 1 })] })],
    });
    expect(Object.is(boundarySb.music?.volumeDb, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.duckDb, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.fadeInSec, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.fadeOutSec, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.startOffsetSec, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.duckAttackSec, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.duckReleaseSec, 0)).toBe(true);
    expect(Object.is(boundarySb.music?.duckHoldSec, 0)).toBe(true);

    const extremesSb = storyboard({
      music: { file: "a.flac", volumeDb: -60, duckDb: -48 },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "b0", durationSec: 1 })] })],
    });
    expect(extremesSb.music).toEqual({ file: "a.flac", volumeDb: -60, duckDb: -48 });

    const maxVolSb = storyboard({
      music: { file: "b.m4a", volumeDb: 12, duckDb: 0 },
      scenes: [scene({ pageId: "p1", beats: [beat({ id: "b0", durationSec: 1 })] })],
    });
    expect(maxVolSb.music).toEqual({ file: "b.m4a", volumeDb: 12, duckDb: 0 });

    // Invalid music specs reject with INVALID_VALUE and matching `music.*` astPath
    const invalidCases: readonly { readonly music: unknown; readonly expectedPath: string }[] = [
      { music: "bed.mp3", expectedPath: "music" },
      { music: null, expectedPath: "music" },
      { music: [], expectedPath: "music" },
      { music: {}, expectedPath: "music.file" },
      { music: { file: "" }, expectedPath: "music.file" },
      { music: { file: "   " }, expectedPath: "music.file" },
      { music: { file: "bed\n.mp3" }, expectedPath: "music.file" },
      { music: { file: 123 }, expectedPath: "music.file" },
      { music: { file: "bed.mp3", unknownKey: 1 }, expectedPath: "music.unknownKey" },
      { music: { file: "bed.mp3", volumeDb: -61 }, expectedPath: "music.volumeDb" },
      { music: { file: "bed.mp3", volumeDb: 13 }, expectedPath: "music.volumeDb" },
      { music: { file: "bed.mp3", volumeDb: Number.NaN }, expectedPath: "music.volumeDb" },
      {
        music: { file: "bed.mp3", volumeDb: Number.POSITIVE_INFINITY },
        expectedPath: "music.volumeDb",
      },
      { music: { file: "bed.mp3", duckDb: 1 }, expectedPath: "music.duckDb" },
      { music: { file: "bed.mp3", duckDb: -49 }, expectedPath: "music.duckDb" },
      {
        music: { file: "bed.mp3", duckDb: Number.NEGATIVE_INFINITY },
        expectedPath: "music.duckDb",
      },
      { music: { file: "bed.mp3", fadeInSec: -0.01 }, expectedPath: "music.fadeInSec" },
      { music: { file: "bed.mp3", fadeOutSec: -1 }, expectedPath: "music.fadeOutSec" },
      { music: { file: "bed.mp3", startOffsetSec: -0.5 }, expectedPath: "music.startOffsetSec" },
      { music: { file: "bed.mp3", duckAttackSec: -0.1 }, expectedPath: "music.duckAttackSec" },
      { music: { file: "bed.mp3", duckReleaseSec: -0.1 }, expectedPath: "music.duckReleaseSec" },
      { music: { file: "bed.mp3", duckHoldSec: -0.1 }, expectedPath: "music.duckHoldSec" },
      { music: { file: "bed.mp3", loop: "yes" }, expectedPath: "music.loop" },
      { music: { file: "bed.mp3", fadeInSec: Number.NaN }, expectedPath: "music.fadeInSec" },
    ];

    for (const tc of invalidCases) {
      const err = expectInvalidValue(() =>
        builders.normalizeStoryboardSpec({
          music: tc.music,
          scenes: [{ pageId: "p1", beats: [{ id: "b0", durationSec: 1 }] }],
        }),
      );
      expect(err.astPath, JSON.stringify(tc.music)).toBe(tc.expectedPath);
    }
  });

  it("canonicalizes StoryboardSpec.video presets and plain VideoConfig, omits 720pDraft, and preserves finite f64 values for validateVideoConfig (Scenario 1)", () => {
    expect(Object.keys(VIDEO_PRESETS).toSorted()).toEqual([
      "1080p",
      "portrait4x5",
      "square1080p",
      "vertical1080p",
    ]);
    expect("720pDraft" in VIDEO_PRESETS).toBe(false);

    const baseScenes = [scene({ pageId: "p1", beats: [beat({ id: "b0", durationSec: 1 })] })];

    // All 4 presets expand to deep-frozen canonical VideoConfig clones without mutating VIDEO_PRESETS
    for (const presetName of ["1080p", "vertical1080p", "square1080p", "portrait4x5"] as const) {
      const presetRef = VIDEO_PRESETS[presetName];
      const wasPresetFrozen = Object.isFrozen(presetRef);
      const sb = storyboard({ video: presetName, scenes: baseScenes });
      expect(sb.video).toEqual(presetRef);
      expect(sb.video).not.toBe(presetRef);
      expect(Object.isFrozen(sb)).toBe(true);
      expect(Object.isFrozen(sb.video)).toBe(true);
      expect(Object.isFrozen(presetRef)).toBe(wasPresetFrozen);
    }

    // Explicit plain VideoConfig with -0 normalization and finite f64 passthrough (e.g., odd/out-of-range/large finite numbers flow to validateVideoConfig)
    const customSb = storyboard({
      video: { widthPx: 3840, heightPx: 2160, fps: 60 },
      scenes: baseScenes,
    });
    expect(customSb.video).toEqual({ widthPx: 3840, heightPx: 2160, fps: 60 });
    expect(Object.isFrozen(customSb.video)).toBe(true);

    const zeroAndLargeSb = storyboard({
      video: { widthPx: -0, heightPx: 1e40, fps: 1921 },
      scenes: baseScenes,
    });
    expect(Object.is(zeroAndLargeSb.video?.widthPx, 0)).toBe(true);
    expect(zeroAndLargeSb.video?.heightPx).toBe(1e40);
    expect(zeroAndLargeSb.video?.fps).toBe(1921);

    // Omitting video or passing undefined omits own `video` property
    const omittedSb = storyboard({ video: undefined, scenes: baseScenes });
    expect(Object.hasOwn(omittedSb, "video")).toBe(false);

    // Invalid presets, non-objects, unknown keys, non-number fields, NaN/Infinity reject with INVALID_VALUE and matching astPath
    const invalidVideoCases: readonly { readonly video: unknown; readonly expectedPath: string }[] =
      [
        { video: "720pDraft", expectedPath: "video" },
        { video: "4k", expectedPath: "video" },
        { video: "", expectedPath: "video" },
        { video: null, expectedPath: "video" },
        { video: 1080, expectedPath: "video" },
        { video: [], expectedPath: "video" },
        {
          video: { widthPx: 1920, heightPx: 1080, fps: 30, extra: true },
          expectedPath: "video.extra",
        },
        { video: { widthPx: "1920", heightPx: 1080, fps: 30 }, expectedPath: "video.widthPx" },
        { video: { heightPx: 1080, fps: 30 }, expectedPath: "video.widthPx" },
        { video: { widthPx: 1920, heightPx: null, fps: 30 }, expectedPath: "video.heightPx" },
        { video: { widthPx: 1920, heightPx: 1080, fps: "30" }, expectedPath: "video.fps" },
        { video: { widthPx: Number.NaN, heightPx: 1080, fps: 30 }, expectedPath: "video.widthPx" },
        {
          video: { widthPx: 1920, heightPx: Number.POSITIVE_INFINITY, fps: 30 },
          expectedPath: "video.heightPx",
        },
        {
          video: { widthPx: 1920, heightPx: 1080, fps: Number.NEGATIVE_INFINITY },
          expectedPath: "video.fps",
        },
      ];
    for (const tc of invalidVideoCases) {
      const err = expectInvalidValue(() =>
        builders.normalizeStoryboardSpec({
          video: tc.video,
          scenes: [{ pageId: "p1", beats: [{ id: "b0", durationSec: 1 }] }],
        }),
      );
      expect(err.astPath, JSON.stringify(tc.video)).toBe(tc.expectedPath);
    }
  });

  it("normalizes morph transition shorthand/object forms and rejects unknown keys or invalid durationSec with exact astPath (Scenario 1)", () => {
    // Shorthand "morph", { type: "morph" }, and { type: "morph", durationSec }
    const scShort = scene({
      pageId: "p1",
      transition: "morph",
      beats: [{ durationSec: 1.0 }],
    });
    expect(scShort.transition).toEqual({ type: "morph" });
    expect(Object.isFrozen(scShort.transition)).toBe(true);

    const scObj = scene({
      pageId: "p1",
      transition: { type: "morph" },
      beats: [{ durationSec: 1.0 }],
    });
    expect(scObj.transition).toEqual({ type: "morph" });
    expect(Object.isFrozen(scObj.transition)).toBe(true);

    const scDur = scene({
      pageId: "p1",
      transition: { type: "morph", durationSec: 0.8 },
      beats: [{ durationSec: 1.0 }],
    });
    expect(scDur.transition).toEqual({ type: "morph", durationSec: 0.8 });
    expect(Object.isFrozen(scDur.transition)).toBe(true);

    const sb = storyboard({
      scenes: [
        { pageId: "p1", transition: "morph", beats: [{ durationSec: 1.0 }] },
        {
          pageId: "p2",
          transition: { type: "morph", durationSec: 0.8 },
          beats: [{ durationSec: 1.0 }],
        },
        { pageId: "p3", beats: [{ durationSec: 1.0 }] },
      ],
    });
    expect(sb.scenes[0]?.transition).toEqual({ type: "morph" });
    expect(sb.scenes[1]?.transition).toEqual({ type: "morph", durationSec: 0.8 });
    expect(Object.isFrozen(sb.scenes[0]?.transition)).toBe(true);
    expect(Object.isFrozen(sb.scenes[1]?.transition)).toBe(true);

    // Raw unbuilt StoryboardSpec passes through normalizeStoryboardSpec identically
    const rawNorm = builders.normalizeStoryboardSpec({
      scenes: [
        { pageId: "p1", transition: "morph", beats: [{ durationSec: 1.0 }] },
        {
          pageId: "p2",
          transition: { type: "morph", durationSec: 0.8 },
          beats: [{ durationSec: 1.0 }],
        },
      ],
    });
    expect(rawNorm.scenes[0]?.transition).toEqual({ type: "morph" });
    expect(rawNorm.scenes[1]?.transition).toEqual({ type: "morph", durationSec: 0.8 });

    // Unknown keys on morph transition (e.g., `direction`) & unknown `defaults.morphDurationSec`
    const sceneDirErr = expectInvalidValue(() =>
      Reflect.apply(scene, undefined, [
        {
          pageId: "p1",
          transition: { type: "morph", direction: "left" },
          beats: [{ durationSec: 1.0 }],
        },
      ]),
    );
    expect(sceneDirErr.astPath).toBe("scene.transition.direction");

    const sbDirErr = expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        {
          scenes: [
            {
              pageId: "p1",
              transition: { type: "morph", direction: "left" },
              beats: [{ durationSec: 1.0 }],
            },
          ],
        },
      ]),
    );
    expect(sbDirErr.astPath).toBe("scenes[0].transition.direction");

    const rawDirErr = expectInvalidValue(() =>
      builders.normalizeStoryboardSpec({
        scenes: [
          {
            pageId: "p1",
            transition: { type: "morph", extra: undefined },
            beats: [{ durationSec: 1.0 }],
          },
        ],
      }),
    );
    expect(rawDirErr.astPath).toBe("scenes[0].transition.extra");

    const defaultsErr = expectInvalidValue(() =>
      Reflect.apply(storyboard, undefined, [
        {
          defaults: { morphDurationSec: 0.6 },
          scenes: [{ pageId: "p1", beats: [{ durationSec: 1.0 }] }],
        },
      ]),
    );
    expect(defaultsErr.astPath).toBe("defaults.morphDurationSec");

    const rawDefaultsErr = expectInvalidValue(() =>
      builders.normalizeStoryboardSpec({
        defaults: { morphDurationSec: 0.6 },
        scenes: [{ pageId: "p1", beats: [{ durationSec: 1.0 }] }],
      }),
    );
    expect(rawDefaultsErr.astPath).toBe("defaults.morphDurationSec");

    // Non-positive, non-finite, and f32-underflow durationSec rejected with exact astPath
    for (const badDur of [
      0,
      -0.5,
      Number.NaN,
      Number.POSITIVE_INFINITY,
      Number.NEGATIVE_INFINITY,
      1e-46,
    ]) {
      const scErr = expectInvalidValue(() =>
        scene({
          pageId: "p1",
          transition: { type: "morph", durationSec: badDur },
          beats: [{ durationSec: 1.0 }],
        }),
      );
      expect(scErr.astPath, `scene badDur=${String(badDur)}`).toBe("scene.transition.durationSec");

      const sbErr = expectInvalidValue(() =>
        storyboard({
          scenes: [
            {
              pageId: "p1",
              transition: { type: "morph", durationSec: badDur },
              beats: [{ durationSec: 1.0 }],
            },
          ],
        }),
      );
      expect(sbErr.astPath, `sb badDur=${String(badDur)}`).toBe("scenes[0].transition.durationSec");

      const rawErr = expectInvalidValue(() =>
        builders.normalizeStoryboardSpec({
          scenes: [
            {
              pageId: "p1",
              transition: { type: "morph", durationSec: badDur },
              beats: [{ durationSec: 1.0 }],
            },
          ],
        }),
      );
      expect(rawErr.astPath, `raw badDur=${String(badDur)}`).toBe(
        "scenes[0].transition.durationSec",
      );
    }
  });

  it("validates, canonicalizes, and deep-freezes morph exclude/pairs overrides strictly (Scenario 8)", () => {
    // 1. Empty exclude/pairs arrays canonicalize out to `{ type: "morph" }`
    const emptyBuilt = scene({
      pageId: "p1",
      transition: { type: "morph", exclude: [], pairs: [] },
      beats: [{ durationSec: 1.0 }],
    });
    expect(emptyBuilt.transition).toEqual({ type: "morph" });
    expect(Object.hasOwn(emptyBuilt.transition ?? {}, "exclude")).toBe(false);
    expect(Object.hasOwn(emptyBuilt.transition ?? {}, "pairs")).toBe(false);

    const emptyRaw = builders.normalizeStoryboardSpec({
      scenes: [
        {
          pageId: "p1",
          transition: { type: "morph", durationSec: 0.8, exclude: [], pairs: [] },
          beats: [{ durationSec: 1.0 }],
        },
      ],
    });
    expect(emptyRaw.scenes[0]?.transition).toEqual({ type: "morph", durationSec: 0.8 });
    expect(Object.hasOwn(emptyRaw.scenes[0]?.transition ?? {}, "exclude")).toBe(false);
    expect(Object.hasOwn(emptyRaw.scenes[0]?.transition ?? {}, "pairs")).toBe(false);

    // 2. Non-empty exclude/pairs deep-freeze intact, including self-pairs, swaps, chains, and prototype-key IDs
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: {
            type: "morph",
            durationSec: 0.8,
            exclude: ["__proto__", "constructor", "toString"],
            pairs: [
              { from: "a", to: "b" },
              { from: "b", to: "a" },
              { from: "c", to: "c" },
              { from: "valueOf", to: "hasOwnProperty" },
            ],
          },
          beats: [{ durationSec: 1.0 }],
        }),
      ],
    });
    const tr = validSb.scenes[0]?.transition;
    expect(tr).toEqual({
      type: "morph",
      durationSec: 0.8,
      exclude: ["__proto__", "constructor", "toString"],
      pairs: [
        { from: "a", to: "b" },
        { from: "b", to: "a" },
        { from: "c", to: "c" },
        { from: "valueOf", to: "hasOwnProperty" },
      ],
    });
    expect(Object.isFrozen(tr)).toBe(true);
    if (tr?.type === "morph") {
      expect(Object.isFrozen(tr.exclude)).toBe(true);
      expect(Object.isFrozen(tr.pairs)).toBe(true);
      expect(Object.isFrozen(tr.pairs?.[0])).toBe(true);
    }

    // 3. Duplicate prototype-key IDs in exclude/pairs are rejected cleanly by Set without prototype pollution
    const protoDupEx = expectInvalidValue(() =>
      scene({
        pageId: "p1",
        transition: { type: "morph", exclude: ["__proto__", "__proto__"] },
        beats: [{ durationSec: 1.0 }],
      }),
    );
    expect(protoDupEx.astPath).toBe("scene.transition.exclude[1]");

    const protoConflict = expectInvalidValue(() =>
      scene({
        pageId: "p1",
        transition: {
          type: "morph",
          exclude: ["constructor"],
          pairs: [{ from: "constructor", to: "toString" }],
        },
        beats: [{ durationSec: 1.0 }],
      }),
    );
    expect(protoConflict.astPath).toBe("scene.transition.pairs[0].from");

    // 4. Reject exclude/pairs on cut/fade/slide and unknown keys on morph or MorphPair
    const sparseExclude: string[] = [];
    sparseExclude[0] = "a";
    sparseExclude[2] = "b";
    const sparsePairs: { readonly from: string; readonly to: string }[] = [];
    sparsePairs[0] = { from: "a", to: "b" };
    sparsePairs.length = 2;

    for (const [label, badTr, expectedPath] of [
      ["exclude on cut", { type: "cut", exclude: ["a"] }, "scenes[0].transition.exclude"],
      ["pairs on fade", { type: "fade", pairs: [] }, "scenes[0].transition.pairs"],
      [
        "exclude on slide",
        { type: "slide", direction: "left", exclude: ["a"] },
        "scenes[0].transition.exclude",
      ],
      [
        "unknown key on MorphPair",
        { type: "morph", pairs: [{ from: "a", to: "b", extra: 1 }] },
        "scenes[0].transition.pairs[0].extra",
      ],
      [
        "non-plain prototype-inherited MorphPair",
        { type: "morph", pairs: [Object.create({ from: "a", to: "b" })] },
        "scenes[0].transition.pairs[0]",
      ],
      ["non-array exclude", { type: "morph", exclude: "a" }, "scenes[0].transition.exclude"],
      [
        "non-array pairs",
        { type: "morph", pairs: { from: "a", to: "b" } },
        "scenes[0].transition.pairs",
      ],
      [
        "sparse exclude",
        { type: "morph", exclude: sparseExclude },
        "scenes[0].transition.exclude[1]",
      ],
      ["sparse pairs", { type: "morph", pairs: sparsePairs }, "scenes[0].transition.pairs[1]"],
      ["non-string exclude", { type: "morph", exclude: [42] }, "scenes[0].transition.exclude[0]"],
      ["empty exclude", { type: "morph", exclude: [""] }, "scenes[0].transition.exclude[0]"],
      [
        "whitespace exclude",
        { type: "morph", exclude: ["   "] },
        "scenes[0].transition.exclude[0]",
      ],
      [
        "control char exclude",
        { type: "morph", exclude: ["a\nb"] },
        "scenes[0].transition.exclude[0]",
      ],
      [
        "duplicate exclude",
        { type: "morph", exclude: ["a", "a"] },
        "scenes[0].transition.exclude[1]",
      ],
      [
        "empty pair.from",
        { type: "morph", pairs: [{ from: "", to: "b" }] },
        "scenes[0].transition.pairs[0].from",
      ],
      [
        "whitespace pair.to",
        { type: "morph", pairs: [{ from: "a", to: "\t " }] },
        "scenes[0].transition.pairs[0].to",
      ],
      [
        "control char pair.to",
        { type: "morph", pairs: [{ from: "a", to: "b\u0085" }] },
        "scenes[0].transition.pairs[0].to",
      ],
      [
        "missing pair.to",
        { type: "morph", pairs: [{ from: "a" }] },
        "scenes[0].transition.pairs[0].to",
      ],
      [
        "duplicate pair.from",
        {
          type: "morph",
          pairs: [
            { from: "a", to: "b" },
            { from: "a", to: "c" },
          ],
        },
        "scenes[0].transition.pairs[1].from",
      ],
      [
        "duplicate pair.to",
        {
          type: "morph",
          pairs: [
            { from: "a", to: "b" },
            { from: "c", to: "b" },
          ],
        },
        "scenes[0].transition.pairs[1].to",
      ],
      [
        "exclude intersects pair.from",
        { type: "morph", exclude: ["a"], pairs: [{ from: "a", to: "b" }] },
        "scenes[0].transition.pairs[0].from",
      ],
      [
        "exclude intersects pair.to",
        { type: "morph", exclude: ["b"], pairs: [{ from: "a", to: "b" }] },
        "scenes[0].transition.pairs[0].to",
      ],
    ] as const) {
      // Validated even on final scene (single-scene storyboard) in both storyboard() and raw normalizeStoryboardSpec()
      const sbErr = expectInvalidValue(() =>
        Reflect.apply(storyboard, undefined, [
          {
            scenes: [{ pageId: "p1", transition: badTr, beats: [{ durationSec: 1.0 }] }],
          },
        ]),
      );
      expect(sbErr.astPath, `storyboard ${label}`).toBe(expectedPath);

      const rawErr = expectInvalidValue(() =>
        builders.normalizeStoryboardSpec({
          scenes: [{ pageId: "p1", transition: badTr, beats: [{ durationSec: 1.0 }] }],
        }),
      );
      expect(rawErr.astPath, `raw ${label}`).toBe(expectedPath);
    }

    // 5. Cyclic pair structure rejected
    const cyclicPair: Record<string, unknown> = { from: "a" };
    cyclicPair.to = cyclicPair;
    const cyclicErr = expectInvalidValue(() =>
      builders.normalizeStoryboardSpec({
        scenes: [
          {
            pageId: "p1",
            transition: { type: "morph", pairs: [cyclicPair] },
            beats: [{ durationSec: 1.0 }],
          },
        ],
      }),
    );
    expect(cyclicErr.astPath).toBe("scenes[0].transition.pairs[0].to");
  });

  it("accepts multiline \\n labels in chart/table/list/sankey/mark selectors while keeping empty, control chars, and identifier \\n rejected", () => {
    const ml = "Q1\n2026";
    const mlSeries = "Core\nRevenue";

    // 1. All selector builders accepting IndexOrName / { label } accept `\n` verbatim and round-trip through raw storyboard()
    const validSelectors = [
      target.bar("c1", ml),
      target.groupedBar("c2", { category: ml, series: mlSeries }),
      target.stackedSegment("c3", { category: ml, series: mlSeries }),
      target.stackCategory("c3", ml),
      target.bridgeStep("c4", "Net\nIncome"),
      target.series("c5", mlSeries),
      target.range("c6", "DCF\nRange"),
      target.xyPoint("c7", { series: mlSeries, point: "Outlier\nCo" }),
      target.slice("c8", "Cloud\nTier"),
      target.tile("c9", "North\nAmerica"),
      target.tile("c10", { group: "EMEA\nCore", item: "UK\nOps" }),
      target.treemapGroup("c10", "EMEA\nCore"),
      target.sankeyStage("c11", "Stage 1\nRevenue"),
      target.sankeyNode("c11", { label: "Gross\nProfit" }),
      target.sankeyPath("c11", [{ label: "Total\nRev" }, { label: "Gross\nProfit" }]),
      target.mark("c1", { label: "Peak\nTarget" }),
      target.mark("c1", { label: "Peak\nTarget", kind: "callout" }),
      // Blank-multiline strings pass builder validation (deferred to resolver UNKNOWN_TARGET, matching "   ")
      target.bar("c1", "\n"),
      target.bar("c1", "  \n  "),
      target.sankeyNode("c11", { label: "\n" }),
      target.mark("c1", { label: " \n " }),
    ];

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: validSelectors.map((sel, i) => ({
            id: `b-${i}`,
            durationSec: 1,
            actions: [{ effect: "highlight", target: sel }],
          })),
        }),
      ],
    });
    expect(sb.scenes[0]?.beats).toHaveLength(validSelectors.length);
    const rawRoundTrip = builders.normalizeStoryboardSpec(JSON.parse(JSON.stringify(sb)));
    expect(rawRoundTrip).toEqual(sb);

    // 2. Empty strings and non-`\n` control characters remain rejected on label selectors
    for (const badLabel of ["", "a\rb", "a\r\nb", "a\tb", "a\0b", "a\x7fb", "a\x85b"]) {
      expectInvalidValue(() => target.bar("c1", badLabel));
      expectInvalidValue(() => target.sankeyNode("c11", { label: badLabel }));
      expectInvalidValue(() => target.sankeyPath("c11", [{ label: badLabel }, { nodeId: "n2" }]));
      expectInvalidValue(() => target.mark("c1", { label: badLabel }));
    }

    // 3. Identifier fields continue rejecting `\n`
    expectInvalidValue(() => target.node("bad\nid"));
    expectInvalidValue(() => target.span("bad\nspan"));
    expectInvalidValue(() => target.sankeyNode("c11", "bad\nnode"));
    expectInvalidValue(() => target.sankeyNode("c11", { nodeId: "bad\nnode" }));
    expectInvalidValue(() => target.sankeyLink("c11", { sourceId: "a\nb", targetId: "c" }));
    expectInvalidValue(() => target.sankeyLink("c11", { sourceId: "a", targetId: "c\nd" }));
    expectInvalidValue(() => target.diagramAnchor("diag", "bad\nanchor"));
    expectInvalidValue(() =>
      target.diagramConnector("diag", { fromAnchor: "a\nb", toAnchor: "c" }),
    );
    expectInvalidValue(() =>
      target.diagramConnector("diag", { fromAnchor: "a", toAnchor: "b\nc" }),
    );
    expectInvalidValue(() =>
      target.diagramConnectorLabel("diag", { connector: 0, label: { elementId: "lbl\n1" } }),
    );
    expectInvalidValue(() => target.svgElement("art", "elem\n1"));
    expectInvalidValue(() =>
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", exclude: ["bad\nid"] },
            beats: [{ durationSec: 1 }],
          }),
        ],
      }),
    );
    expectInvalidValue(() =>
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", pairs: [{ from: "a\nb", to: "c" }] },
            beats: [{ durationSec: 1 }],
          }),
        ],
      }),
    );
    expectInvalidValue(() => beat({ id: "beat\n1", durationSec: 1 }));
    expectInvalidValue(() => scene({ pageId: "page\n1", beats: [{ durationSec: 1 }] }));
  });
});
