import { describe, expect, it } from "vitest";

import type { DocumentTargets } from "../../src/audit.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { beat, scene, storyboard, target } from "../../src/video/builders.js";
import { frameTargetKey } from "../../src/video/resolver/index.js";
import type { FrameState } from "../../src/video/runtime.js";
import type { ActionSpec, ChartPart } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";
import { assertNoDuplicateOverrideTargets } from "../helpers/video-timeline.js";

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

function effectiveTblPnlOp(
  state: FrameState,
  section: "header" | "body",
  rowIndex: number,
  colStart: number,
  colSpan = 1,
): number {
  const m = overridesMap(state);
  const rowKey =
    section === "header"
      ? frameTargetKey({ type: "tableHeaderRow", id: "tbl-pnl", index: rowIndex })
      : frameTargetKey({ type: "tableBodyRow", id: "tbl-pnl", index: rowIndex });
  const rOp = m.get(rowKey)?.opacity ?? 1;
  let colOp = 0;
  for (let c = colStart; c < colStart + colSpan; c += 1) {
    const op =
      m.get(frameTargetKey({ type: "tableColumn", id: "tbl-pnl", index: c }))?.opacity ?? 1;
    if (op > colOp) {
      colOp = op;
    }
  }
  const cOp =
    m.get(
      frameTargetKey({
        type: "tableCell",
        id: "tbl-pnl",
        section,
        rowIndex,
        colIndex: colStart,
      }),
    )?.opacity ?? 1;
  return rOp * colOp * cOp;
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

  it("Scenario 1 & 2: cohort-keyed intra-beat fractional handoffs scale with beatDurations, stay zero-flash across midpoints, eliminate LONG_STATIC_HOLD, and reject activeDurationSec === 0", () => {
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

    // Solve the same storyboard at 4.0s vs 8.0s beat duration -> handoff shifts strictly to 0.5 * activeDurationSec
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

    // Scenario 2: Fractional timing on activeDurationSec === 0 beat emits INVALID_BEAT_TIMING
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

  it("unifies table row/cell and column spotlights into one pool with zero-flash row<->column and cell<->column cross-fades and union multi-target highlights", () => {
    const targets = makeTrack2Targets();

    // 1. Cross-beat row -> column -> cell handoffs with releaseDurationSec=0.4 (> 0.2 default ramp-in)
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0-row",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl-pnl", "Adj. EBITDA"),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b1-col",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableColumn("tbl-pnl", "FY26E"),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b2-cell",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableCell("tbl-pnl", { row: "Free Cash Flow", column: "FY25" }),
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const tl = solveVideoTimeline({ storyboard: sb, targets, video: fps20 });

    // Row 1 -> Col 2 handoff [1.0s..1.4s] = frames 20..28
    let prevRowOnly = 1.0;
    let prevColOnly = 0.3;
    let prevSpanSec = 0.3;
    let prevHeaderPeer = 1.0;
    for (let f = 20; f <= 28; f += 1) {
      const u = tl.stateAt(f);
      expect(u.type).toBe("frame");
      if (u.type !== "frame") {
        continue;
      }
      assertNoDuplicateOverrideTargets(u.state);
      // Background cells (not row 1, not col 2) stay rock-steady at 0.30 (zero brightness flash, zero dark dip!)
      expect(effectiveTblPnlOp(u.state, "body", 2, 0)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlOp(u.state, "body", 2, 1)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlOp(u.state, "body", 3, 1)).toBeCloseTo(0.3, 9);
      // Shared intersection cell (row 1, col 2) stays rock-steady at 1.0
      expect(effectiveTblPnlOp(u.state, "body", 1, 2)).toBeCloseTo(1.0, 9);
      // Header col 2 stays 1.0; header cols 0 & 1 dim smoothly 1.0 -> 0.30
      expect(effectiveTblPnlOp(u.state, "header", 0, 2)).toBeCloseTo(1.0, 9);
      const hdrPeer = effectiveTblPnlOp(u.state, "header", 0, 0);
      expect(hdrPeer).toBeLessThanOrEqual(prevHeaderPeer + 1e-9);
      prevHeaderPeer = hdrPeer;
      // Row-only (1, 0) dims 1.0 -> 0.30; col-only (2, 2) and colSpan:3 section row (0, 0) brighten 0.30 -> 1.0
      const rowOnly = effectiveTblPnlOp(u.state, "body", 1, 0);
      const colOnly = effectiveTblPnlOp(u.state, "body", 2, 2);
      const spanSec = effectiveTblPnlOp(u.state, "body", 0, 0, 3);
      expect(rowOnly).toBeLessThanOrEqual(prevRowOnly + 1e-9);
      expect(colOnly).toBeGreaterThanOrEqual(prevColOnly - 1e-9);
      expect(spanSec).toBeGreaterThanOrEqual(prevSpanSec - 1e-9);
      prevRowOnly = rowOnly;
      prevColOnly = colOnly;
      prevSpanSec = spanSec;
    }
    expect(prevRowOnly).toBeCloseTo(0.3, 9);
    expect(prevColOnly).toBeCloseTo(1.0, 9);
    expect(prevSpanSec).toBeCloseTo(1.0, 9);
    expect(prevHeaderPeer).toBeCloseTo(0.3, 9);

    // Settled pure column beat (t = 1.6s = frame 32): emits compact tableColumn overrides only
    const fColSettled = tl.stateAt(32);
    expect(fColSettled.type).toBe("frame");
    if (fColSettled.type === "frame") {
      const ovs = fColSettled.state.overrides ?? [];
      expect(ovs.every((o) => o.target.type === "tableColumn")).toBe(true);
      expect(effectiveTblPnlOp(fColSettled.state, "body", 2, 2)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(fColSettled.state, "body", 2, 1)).toBeCloseTo(0.3, 9);
    }

    // Col 2 -> Cell(2, 1) handoff [2.0s..2.4s] = frames 40..48
    let prevHdrBack = 0.3;
    for (let f = 40; f <= 48; f += 1) {
      const u = tl.stateAt(f);
      expect(u.type).toBe("frame");
      if (u.type !== "frame") {
        continue;
      }
      assertNoDuplicateOverrideTargets(u.state);
      // Background cells stay constant at 0.30
      expect(effectiveTblPnlOp(u.state, "body", 1, 0)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlOp(u.state, "body", 3, 1)).toBeCloseTo(0.3, 9);
      // Header col 0 brightens smoothly 0.30 -> 1.0 as column spotlight releases into body-cell spotlight
      const hdrBack = effectiveTblPnlOp(u.state, "header", 0, 0);
      expect(hdrBack).toBeGreaterThanOrEqual(prevHdrBack - 1e-9);
      prevHdrBack = hdrBack;
    }
    expect(prevHdrBack).toBeCloseTo(1.0, 9);

    // 2. Simultaneous union targets: [tableBodyRow(1), tableColumn(2)] keeps union at 1.0 and background at 0.30 (no double-dim to 0.09)
    const unionSb = storyboard({
      defaults: { beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-union",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.tableBodyRow("tbl-pnl", "Adj. EBITDA"),
                    target.tableColumn("tbl-pnl", "FY26E"),
                  ],
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const unionTl = solveVideoTimeline({ storyboard: unionSb, targets, video: fps20 });
    const fUnion = unionTl.stateAt(10);
    expect(fUnion.type).toBe("frame");
    if (fUnion.type === "frame") {
      assertNoDuplicateOverrideTargets(fUnion.state);
      expect(effectiveTblPnlOp(fUnion.state, "body", 1, 0)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(fUnion.state, "body", 1, 2)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(fUnion.state, "body", 2, 2)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(fUnion.state, "body", 2, 1)).toBeCloseTo(0.3, 9);
      expect(effectiveTblPnlOp(fUnion.state, "header", 0, 2)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(fUnion.state, "header", 0, 0)).toBeCloseTo(0.3, 9);
    }

    // 3. Header row -> column handoff keeps header col 2 at 1.0, dims header col 0 smoothly 1.0 -> 0.30, and holds body peers at 0.30
    const hdrToColSb = storyboard({
      defaults: { releaseDurationSec: 0.4, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0-hdr",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableHeaderRow("tbl-pnl", 0),
                  dimOpacity: 0.3,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b1-col",
              durationSec: 1.0,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableColumn("tbl-pnl", "FY26E"),
                  dimOpacity: 0.3,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const hdrToColTl = solveVideoTimeline({ storyboard: hdrToColSb, targets, video: fps20 });
    let prevHdrCol0 = 1.0;
    for (let f = 20; f <= 28; f += 1) {
      const u = hdrToColTl.stateAt(f);
      expect(u.type).toBe("frame");
      if (u.type !== "frame") {
        continue;
      }
      assertNoDuplicateOverrideTargets(u.state);
      expect(effectiveTblPnlOp(u.state, "header", 0, 2)).toBeCloseTo(1.0, 9);
      expect(effectiveTblPnlOp(u.state, "body", 1, 0)).toBeCloseTo(0.3, 9);
      const hdrCol0 = effectiveTblPnlOp(u.state, "header", 0, 0);
      expect(hdrCol0).toBeLessThanOrEqual(prevHdrCol0 + 1e-9);
      prevHdrCol0 = hdrCol0;
    }
    expect(prevHdrCol0).toBeCloseTo(0.3, 9);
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
