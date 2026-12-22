import { expect } from "vitest";

import type { DocumentTargets, NodeTargetInfo } from "../../src/audit.js";
import { frameTargetKey } from "../../src/video/resolver/index.js";
import type { FrameState } from "../../src/video/runtime.js";

export const RECT = { x: 0, y: 0, width: 200, height: 100 };

export function assertMonotonic(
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

export function makeTimelineTargets(): DocumentTargets {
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

export function assertNoDuplicateOverrideTargets(state: FrameState): void {
  const seen = new Set<string>();
  for (const ov of state.overrides ?? []) {
    const k = frameTargetKey(ov.target);
    expect(seen.has(k)).toBe(false);
    seen.add(k);
  }
}
