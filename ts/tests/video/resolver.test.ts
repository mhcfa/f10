import { describe, expect, it } from "vitest";

import type { DocumentTargets, NodeTargetInfo, PageTargets } from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import {
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  callout,
  chart,
  document,
  donut,
  footballField,
  footballFieldRange,
  fr,
  grid,
  gridItem,
  groupedBars,
  page as docPage,
  pie,
  pieSlice,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  scatter,
  scatterSeries,
  stackedTimelineBars,
  theme,
  timelineBars,
  treemap,
  treemapItem,
  varianceBridge,
} from "../../src/index.js";
import { compile, initNode } from "../../src/node/index.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import { scene, storyboard, target } from "../../src/video/builders.js";
import {
  frameTargetKey,
  resolveStoryboard,
  resolveTargetSelector,
} from "../../src/video/resolver/index.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import type { ActionSpec, StoryboardSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";

const RECT = { x: 0, y: 0, width: 100, height: 50 };

function makeRichDocumentTargets(): DocumentTargets {
  const nodes: NodeTargetInfo[] = [
    { id: "title", kind: "text", astPath: "pages[0].root.children[0].node", rect: RECT },
    { id: "hero-box", kind: "box", astPath: "pages[0].root.children[1].node", rect: RECT },
    { id: "divider", kind: "rule", astPath: "pages[0].root.children[2].node", rect: RECT },
    { id: "photo", kind: "image", astPath: "pages[0].root.children[3].node", rect: RECT },
    { id: "lbl-text", kind: "text", astPath: "pages[0].root.children[4].node", rect: RECT },
    { id: "lbl-box", kind: "box", astPath: "pages[0].root.children[5].node", rect: RECT },
    { id: "unused-node", kind: "box", astPath: "pages[0].root.children[6].node", rect: RECT },

    // 1. timelineBars with all 7 Cartesian mark kinds (+ duplicate mark kind for ambiguity testing)
    {
      id: "c-timeline",
      kind: "chart",
      astPath: "c-timeline",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "timelineBars",
        categories: ["Q1", "Q2", "DupCat", "DupCat"],
        series: [],
        marks: [
          { markIndex: 0, kind: "referenceLine", label: "Target" },
          { markIndex: 1, kind: "categoryLine", label: "Launch" },
          { markIndex: 2, kind: "band", label: "Forecast" },
          { markIndex: 3, kind: "pointMarker", label: "Peak" },
          { markIndex: 4, kind: "callout", label: "Breakout" },
          { markIndex: 5, kind: "growthArrow", label: "+24% YoY" },
          { markIndex: 6, kind: "lineOverlay", label: "Margin %" },
          { markIndex: 7, kind: "referenceLine", label: "Floor" },
          { markIndex: 8, kind: "callout", label: "Target" },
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
            label: "DupCat",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 3 },
            label: "DupCat",
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    // 2. horizontalBars
    {
      id: "c-hbars",
      kind: "chart",
      astPath: "c-hbars",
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
    // 3. groupedBars
    {
      id: "c-grouped",
      kind: "chart",
      astPath: "c-grouped",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "groupedBars",
        categories: ["FY24", "FY25"],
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
    // 4. groupedHorizontalBars
    {
      id: "c-hgrouped",
      kind: "chart",
      astPath: "c-hgrouped",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "groupedHorizontalBars",
        categories: ["US", "EU"],
        series: ["2024", "2025"],
        marks: [],
        targets: [],
      },
    },
    // 5. stackedTimelineBars
    {
      id: "c-stacked",
      kind: "chart",
      astPath: "c-stacked",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "stackedTimelineBars",
        categories: ["Q1", "Q2"],
        series: ["Core", "Add-on"],
        marks: [],
        targets: [],
      },
    },
    // 6. stackedHorizontalBars
    {
      id: "c-hstacked",
      kind: "chart",
      astPath: "c-hstacked",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "stackedHorizontalBars",
        categories: ["A", "B"],
        series: ["S1", "S2"],
        marks: [],
        targets: [],
      },
    },
    // 7. varianceBridge
    {
      id: "c-bridge",
      kind: "chart",
      astPath: "c-bridge",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "varianceBridge",
        categories: ["Start", "Volume", "FX", "End"],
        series: [],
        marks: [],
        targets: [],
      },
    },
    // 8. multiScenarioLines
    {
      id: "c-lines",
      kind: "chart",
      astPath: "c-lines",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "multiScenarioLines",
        categories: ["2024", "2025", "2026"],
        series: ["Base", "Upside"],
        marks: [],
        targets: [],
      },
    },
    // 8b. xyLines
    {
      id: "c-xylines",
      kind: "chart",
      astPath: "c-xylines",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "xyLines",
        categories: [],
        series: ["Vintage 24", "Baseline"],
        marks: [
          { markIndex: 0, kind: "referenceLine", label: "1Y" },
          { markIndex: 1, kind: "band", label: "Target" },
          { markIndex: 2, kind: "pointMarker", label: "Peak" },
          { markIndex: 3, kind: "callout", label: "Breakout" },
        ],
        targets: [
          {
            target: { kind: "series", seriesIndex: 0 },
            label: "Vintage 24",
            hasShape: true,
            hasLabel: true,
            rect: RECT,
          },
          {
            target: { kind: "series", seriesIndex: 1 },
            label: "Baseline",
            hasShape: true,
            hasLabel: true,
            rect: RECT,
          },
        ],
      },
    },
    // 9. stackedArea
    {
      id: "c-area",
      kind: "chart",
      astPath: "c-area",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "stackedArea",
        categories: ["2024", "2025"],
        series: ["Cloud", "OnPrem"],
        marks: [],
        targets: [],
      },
    },
    // 10. footballField
    {
      id: "c-ff",
      kind: "chart",
      astPath: "c-ff",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "footballField",
        categories: ["DCF", "Comps"],
        series: [],
        marks: [],
        targets: [],
      },
    },
    // 11. scatter (with 4 XY marks)
    {
      id: "c-scatter",
      kind: "chart",
      astPath: "c-scatter",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "scatter",
        categories: [],
        series: ["Peers"],
        marks: [
          { markIndex: 0, kind: "referenceLine", label: "Median X" },
          { markIndex: 1, kind: "band", label: "Target Zone" },
          { markIndex: 2, kind: "pointMarker", label: "Focus" },
          { markIndex: 3, kind: "callout", label: "Outlier" },
        ],
        targets: [
          {
            target: { kind: "series", seriesIndex: 0 },
            label: "Peers",
            hasShape: true,
            hasLabel: false,
          },
          {
            target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
            label: "Acme",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 1 },
            label: "Beta",
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    // 12. bubble
    {
      id: "c-bubble",
      kind: "chart",
      astPath: "c-bubble",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "bubble",
        categories: [],
        series: ["Regions"],
        marks: [],
        targets: [
          {
            target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
            label: "APAC",
            hasShape: true,
            hasLabel: true,
          },
        ],
      },
    },
    // 13. pie
    {
      id: "c-pie",
      kind: "chart",
      astPath: "c-pie",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "pie",
        categories: ["Hardware", "Software"],
        series: [],
        marks: [],
        targets: [],
      },
    },
    // 14. donut (with center) & donut without center
    {
      id: "c-donut",
      kind: "chart",
      astPath: "c-donut",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "donut",
        categories: ["Direct", "Partner"],
        series: [],
        marks: [],
        targets: [
          {
            target: { kind: "slice", sliceIndex: 0 },
            label: "Direct",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "slice", sliceIndex: 1 },
            label: "Partner",
            hasShape: true,
            hasLabel: true,
          },
          { target: { kind: "donutCenter" }, label: "$4.2B", hasShape: false, hasLabel: true },
        ],
      },
    },
    {
      id: "c-donut-empty",
      kind: "chart",
      astPath: "c-donut-empty",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "donut",
        categories: ["A"],
        series: [],
        marks: [],
        targets: [
          { target: { kind: "slice", sliceIndex: 0 }, label: "A", hasShape: true, hasLabel: true },
        ],
      },
    },
    // 15. treemap
    {
      id: "c-treemap",
      kind: "chart",
      astPath: "c-treemap",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "treemap",
        categories: ["Core", "Adjacent"],
        series: [],
        marks: [],
        targets: [
          {
            target: { kind: "tile", itemIndex: 0 },
            label: "Core",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 1,
          },
          {
            target: { kind: "tile", itemIndex: 1 },
            label: "Adjacent",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 0,
          },
        ],
      },
    },
    // 16. groupedTreemap
    {
      id: "c-gtreemap",
      kind: "chart",
      astPath: "c-gtreemap",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "groupedTreemap",
        categories: [],
        series: ["EMEA", "APAC"],
        marks: [],
        targets: [
          {
            target: { kind: "treemapGroup", groupIndex: 0 },
            label: "EMEA",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 1,
          },
          {
            target: { kind: "treemapGroup", groupIndex: 1 },
            label: "APAC",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 0,
          },
          {
            target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
            label: "Shared",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 1,
          },
          {
            target: { kind: "tile", groupIndex: 0, itemIndex: 1 },
            label: "UniqueEU",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 0,
          },
          {
            target: { kind: "tile", groupIndex: 1, itemIndex: 0 },
            label: "Shared",
            hasShape: true,
            hasLabel: true,
            layoutOrder: 0,
          },
        ],
      },
    },
    // 17. sankey
    {
      id: "c-sankey",
      kind: "chart",
      astPath: "c-sankey",
      rect: RECT,
      detail: {
        type: "chart",
        preset: "sankey",
        categories: [],
        series: [],
        marks: [],
        sankeyStages: [
          { stageIndex: 0, label: "Revenue", nodeIds: ["rev_a", "rev_b"] },
          { stageIndex: 1, label: "Profit", nodeIds: ["ebitda"] },
        ],
        targets: [
          {
            target: { kind: "sankeyStage", stageIndex: 0 },
            label: "Revenue",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "sankeyStage", stageIndex: 1 },
            label: "Profit",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "sankeyNode", nodeId: "rev_a" },
            label: "Product",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "sankeyNode", nodeId: "rev_b" },
            label: "Product",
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
            target: { kind: "sankeyLink", sourceId: "rev_a", targetId: "ebitda" },
            hasShape: true,
            hasLabel: false,
          },
        ],
      },
    },

    // Table (with colSpan section row & page-space rects)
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
            rect: { x: 0, y: 0, width: 100, height: 15 },
            cells: [
              { colStart: 0, colSpan: 1, rect: { x: 0, y: 0, width: 50, height: 15 } },
              { colStart: 1, colSpan: 1, rect: { x: 50, y: 0, width: 50, height: 15 } },
            ],
          },
        ],
        bodyRows: [
          {
            index: 0,
            kind: "data",
            firstCellText: "Revenue",
            rect: { x: 0, y: 15, width: 100, height: 15 },
            cells: [
              { colStart: 0, colSpan: 1, rect: { x: 0, y: 15, width: 50, height: 15 } },
              { colStart: 1, colSpan: 1, rect: { x: 50, y: 15, width: 50, height: 15 } },
            ],
          },
          {
            index: 1,
            kind: "total",
            firstCellText: "EBITDA",
            rect: { x: 0, y: 30, width: 100, height: 15 },
            cells: [
              { colStart: 0, colSpan: 1, rect: { x: 0, y: 30, width: 50, height: 15 } },
              { colStart: 1, colSpan: 1, rect: { x: 50, y: 30, width: 50, height: 15 } },
            ],
          },
          {
            index: 2,
            kind: "section",
            firstCellText: "SECTION",
            rect: { x: 0, y: 45, width: 100, height: 15 },
            cells: [{ colStart: 0, colSpan: 2, rect: { x: 0, y: 45, width: 100, height: 15 } }],
          },
        ],
        columns: [
          { index: 0, headerText: "Metric", rect: { x: 0, y: 0, width: 50, height: 60 } },
          { index: 1, headerText: "FY26E", rect: { x: 50, y: 0, width: 50, height: 60 } },
        ],
      },
    },
    // List (nested)
    {
      id: "lst",
      kind: "list",
      astPath: "lst",
      rect: RECT,
      detail: {
        type: "list",
        items: [
          { index: 0, depth: 0, text: "Parent A", rect: { x: 0, y: 0, width: 100, height: 15 } },
          { index: 1, depth: 1, text: "Child A1", rect: { x: 10, y: 15, width: 90, height: 15 } },
          { index: 2, depth: 0, text: "Parent B", rect: { x: 0, y: 30, width: 100, height: 15 } },
        ],
      },
    },
    // Diagram with anchors (flat + nested + dual-tagged) + edge + bus + named & unnamed labels
    {
      id: "diag",
      kind: "diagram",
      astPath: "diag",
      rect: RECT,
      detail: {
        type: "diagram",
        anchors: [
          { name: "a", rect: { x: 0, y: 0, width: 40, height: 20 } },
          {
            name: "b",
            rect: { x: 50, y: 0, width: 40, height: 20 },
            elementId: "hero-box",
          },
          { name: "parent", rect: { x: 0, y: 25, width: 100, height: 30 } },
          { name: "childA", rect: { x: 5, y: 30, width: 40, height: 20 }, parentAnchor: "parent" },
          { name: "childB", rect: { x: 55, y: 30, width: 40, height: 20 }, parentAnchor: "parent" },
          { name: "zero-anchor", rect: { x: 0, y: 0, width: 0, height: 0 } },
        ],
        connectors: [
          {
            kind: "edge",
            index: 0,
            fromAnchor: "a",
            toAnchor: "b",
            labels: [
              { index: 0, elementId: "lbl-text", rect: { x: 20, y: 5, width: 25, height: 10 } },
              { index: 1, rect: { x: 20, y: 18, width: 25, height: 10 } },
            ],
          },
          {
            kind: "bus",
            index: 1,
            fromAnchor: "hub",
            labels: [
              { index: 0, elementId: "lbl-box", rect: { x: 40, y: 20, width: 20, height: 10 } },
            ],
            branches: [
              {
                index: 0,
                toAnchor: "leaf-1",
                labels: [{ index: 0, rect: { x: 60, y: 25, width: 18, height: 10 } }],
              },
              { index: 1, toAnchor: "leaf-2", labels: [] },
            ],
          },
        ],
      },
    },
    // Empty diagram (zero connectors -> draw incompatible)
    {
      id: "empty-diag",
      kind: "diagram",
      astPath: "empty-diag",
      rect: RECT,
      detail: {
        type: "diagram",
        anchors: [],
        connectors: [],
      },
    },
  ];

  const page: PageTargets = {
    page: 1,
    pageId: "p1",
    size: { width: 960, height: 540 },
    nodes,
    spans: [],
  };
  return { pages: [page] };
}

describe("target selector resolution across all 17 chart presets + tables, lists, diagrams (Scenario 3)", () => {
  const docTargets = makeRichDocumentTargets();
  const nodeById = new Map<string, NodeTargetInfo>(
    (docTargets.pages[0]?.nodes ?? []).map((n) => [n.id, n]),
  );

  it("resolves every valid positional and name/label/anchor selector to exact canonical FrameTarget", () => {
    const cases: readonly (readonly [Parameters<typeof resolveTargetSelector>[0], unknown])[] = [
      [target.node("title"), { type: "node", id: "title" }],
      [
        target.chartRole("c-timeline", "data"),
        { type: "chartRole", id: "c-timeline", role: "data" },
      ],
      [
        target.bar("c-timeline", "Q2", "shape"),
        {
          type: "chart",
          id: "c-timeline",
          target: { kind: "bar", categoryIndex: 1 },
          part: "shape",
        },
      ],
      [
        target.bar("c-hbars", "South"),
        { type: "chart", id: "c-hbars", target: { kind: "bar", categoryIndex: 1 } },
      ],
      [
        target.groupedBar("c-grouped", { category: "FY25", series: "Plan" }),
        {
          type: "chart",
          id: "c-grouped",
          target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 1 },
        },
      ],
      [
        target.series("c-hgrouped", "2025"),
        { type: "chart", id: "c-hgrouped", target: { kind: "series", seriesIndex: 1 } },
      ],
      [
        target.stackedSegment("c-stacked", { category: "Q2", series: "Add-on" }),
        {
          type: "chart",
          id: "c-stacked",
          target: { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 1 },
        },
      ],
      [
        target.stackCategory("c-hstacked", "B"),
        { type: "chart", id: "c-hstacked", target: { kind: "stackCategory", categoryIndex: 1 } },
      ],
      [
        target.bridgeStep("c-bridge", "FX"),
        { type: "chart", id: "c-bridge", target: { kind: "bridgeStep", stepIndex: 2 } },
      ],
      [
        target.series("c-lines", "Upside"),
        { type: "chart", id: "c-lines", target: { kind: "series", seriesIndex: 1 } },
      ],
      [
        target.series("c-area", "Cloud"),
        { type: "chart", id: "c-area", target: { kind: "series", seriesIndex: 0 } },
      ],
      [
        target.range("c-ff", "Comps"),
        { type: "chart", id: "c-ff", target: { kind: "range", rangeIndex: 1 } },
      ],
      [
        target.xyPoint("c-scatter", { series: "Peers", point: "Beta" }),
        {
          type: "chart",
          id: "c-scatter",
          target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 1 },
        },
      ],
      [
        target.xyPoint("c-bubble", { series: 0, point: "APAC" }),
        {
          type: "chart",
          id: "c-bubble",
          target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
        },
      ],
      [
        target.slice("c-pie", "Software"),
        { type: "chart", id: "c-pie", target: { kind: "slice", sliceIndex: 1 } },
      ],
      [
        target.slice("c-donut", "Partner"),
        { type: "chart", id: "c-donut", target: { kind: "slice", sliceIndex: 1 } },
      ],
      [
        target.donutCenter("c-donut"),
        { type: "chart", id: "c-donut", target: { kind: "donutCenter" } },
      ],
      [
        target.tile("c-treemap", "Adjacent"),
        { type: "chart", id: "c-treemap", target: { kind: "tile", itemIndex: 1 } },
      ],
      [
        target.treemapGroup("c-gtreemap", "APAC"),
        { type: "chart", id: "c-gtreemap", target: { kind: "treemapGroup", groupIndex: 1 } },
      ],
      [
        target.tile("c-gtreemap", { group: "APAC", item: "Shared" }),
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 1, itemIndex: 0 } },
      ],
      [
        target.tile("c-gtreemap", "UniqueEU"),
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 1 } },
      ],
      [
        target.sankeyStage("c-sankey", "Profit"),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyStage", stageIndex: 1 } },
      ],
      [
        target.sankeyNode("c-sankey", "rev_b"),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyNode", nodeId: "rev_b" } },
      ],
      [
        target.sankeyNode("c-sankey", { label: "EBITDA" }),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyNode", nodeId: "ebitda" } },
      ],
      [
        target.sankeyLink("c-sankey", { sourceId: "rev_a", targetId: "ebitda" }),
        {
          type: "chart",
          id: "c-sankey",
          target: { kind: "sankeyLink", sourceId: "rev_a", targetId: "ebitda" },
        },
      ],
      // Marks (Cartesian + XY)
      [
        target.mark("c-timeline", 0),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 0 } },
      ],
      [
        target.mark("c-timeline", { kind: "referenceLine", index: 1 }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 7 } },
      ],
      [
        target.mark("c-timeline", { kind: "growthArrow" }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 5 } },
      ],
      [
        target.mark("c-timeline", { label: "Target", kind: "callout" }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 8 } },
      ],
      [
        target.mark("c-scatter", { kind: "callout" }),
        { type: "chart", id: "c-scatter", target: { kind: "mark", markIndex: 3 } },
      ],
      // Table, list, diagram
      [target.tableHeaderRow("tbl", "Metric"), { type: "tableHeaderRow", id: "tbl", index: 0 }],
      [target.tableBodyRow("tbl", "EBITDA"), { type: "tableBodyRow", id: "tbl", index: 1 }],
      [target.tableColumn("tbl", "FY26E"), { type: "tableColumn", id: "tbl", index: 1 }],
      [target.listItem("lst", "Child A1"), { type: "listItem", id: "lst", index: 1 }],
      [
        target.diagramConnector("diag", { fromAnchor: "a", toAnchor: "b" }),
        { type: "diagramConnector", id: "diag", index: 0 },
      ],
      [
        target.diagramConnector("diag", { fromAnchor: "hub" }),
        { type: "diagramConnector", id: "diag", index: 1 },
      ],
      [
        target.diagramBusBranch("diag", { fromAnchor: "hub" }, "leaf-2"),
        { type: "diagramBusBranch", id: "diag", connectorIndex: 1, branchIndex: 1 },
      ],
      // Diagram connector label WITH elementId normalizes to canonical { type: "node", id }!
      [
        target.diagramConnectorLabel("diag", { connector: 0, label: 0 }),
        { type: "node", id: "lbl-text" },
      ],
      [
        target.diagramConnectorLabel("diag", { connector: 0, label: { elementId: "lbl-text" } }),
        { type: "node", id: "lbl-text" },
      ],
      // Diagram connector label WITHOUT elementId stays diagramConnectorLabel
      [
        target.diagramConnectorLabel("diag", { connector: 0, label: 1 }),
        { type: "diagramConnectorLabel", id: "diag", connectorIndex: 0, labelIndex: 1 },
      ],
      [
        target.diagramConnectorLabel("diag", {
          connector: { fromAnchor: "hub" },
          branch: "leaf-1",
          label: 0,
        }),
        {
          type: "diagramConnectorLabel",
          id: "diag",
          connectorIndex: 1,
          branchIndex: 0,
          labelIndex: 0,
        },
      ],
    ];

    for (const [sel, expected] of cases) {
      const res = resolveTargetSelector(sel, nodeById);
      expect(res.ok).toBe(true);
      if (res.ok && res.selectorType !== "sankeyPath") {
        expect(res.frameTarget).toEqual(expected);
      }
    }
  });

  it("reports UNKNOWN_TARGET and AMBIGUOUS_TARGET accurately with candidate details", () => {
    const unknownCases = [
      target.node("missing"),
      target.bar("title", 0), // node-kind mismatch
      target.donutCenter("c-donut-empty"), // donut without center
      target.tile("c-treemap", { group: 0, item: 0 }), // group forbidden on ungrouped treemap
      target.tile("c-gtreemap", 0), // numeric item without group on groupedTreemap
      target.diagramBusBranch("diag", { fromAnchor: "a", toAnchor: "b" }, 0), // branch on edge
      target.bar("c-timeline", 99),
    ];
    for (const sel of unknownCases) {
      const res = resolveTargetSelector(sel, nodeById);
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe("UNKNOWN_TARGET");
      }
    }

    const ambiguousCases = [
      target.bar("c-timeline", "DupCat"),
      target.mark("c-timeline", { kind: "referenceLine" }),
      target.mark("c-timeline", { label: "Target" }),
      target.tile("c-gtreemap", "Shared"),
      target.sankeyNode("c-sankey", { label: "Product" }),
    ];
    for (const sel of ambiguousCases) {
      const res = resolveTargetSelector(sel, nodeById);
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe("AMBIGUOUS_TARGET");
        expect(res.message).toMatch(/matches/);
      }
    }
  });

  it("reports UNKNOWN_PAGE_ID, EMPTY_STORYBOARD, and EMPTY_SCENE across resolver, audit, and fail-fast solver", () => {
    const expectSolveFailsWith = (
      sb: ReturnType<typeof storyboard>,
      expectedCode: string,
    ): void => {
      let caught: unknown;
      try {
        solveVideoTimeline({ storyboard: sb, targets: docTargets, video: VIDEO_PRESETS["1080p"] });
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(caught.message).toContain(expectedCode);
      }
    };

    const emptyStoryboard = storyboard({ scenes: [] });
    expect(
      resolveStoryboard(emptyStoryboard, docTargets, VIDEO_PRESETS["1080p"]).diagnostics.some(
        (d) => d.code === "EMPTY_STORYBOARD" && d.severity === "error",
      ),
    ).toBe(true);
    const emptyAudit = auditVideoTimeline({
      storyboard: emptyStoryboard,
      targets: docTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(emptyAudit.hasErrors).toBe(true);
    expect(emptyAudit.diagnostics.some((d) => d.code === "EMPTY_STORYBOARD")).toBe(true);
    expectSolveFailsWith(emptyStoryboard, "EMPTY_STORYBOARD");

    const emptyScene = storyboard({ scenes: [scene({ pageId: "p1", beats: [] })] });
    expect(
      resolveStoryboard(emptyScene, docTargets, VIDEO_PRESETS["1080p"]).diagnostics.some(
        (d) => d.code === "EMPTY_SCENE" && d.severity === "error",
      ),
    ).toBe(true);
    const emptySceneAudit = auditVideoTimeline({
      storyboard: emptyScene,
      targets: docTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(emptySceneAudit.hasErrors).toBe(true);
    expect(emptySceneAudit.diagnostics.some((d) => d.code === "EMPTY_SCENE")).toBe(true);
    expectSolveFailsWith(emptyScene, "EMPTY_SCENE");

    const unknownPage = storyboard({
      scenes: [scene({ pageId: "missing-page", beats: [{ pauseAfter: 1 }] })],
    });
    expect(
      resolveStoryboard(unknownPage, docTargets, VIDEO_PRESETS["1080p"]).diagnostics.some(
        (d) =>
          d.code === "UNKNOWN_PAGE_ID" && d.severity === "error" && d.pageId === "missing-page",
      ),
    ).toBe(true);
    const unknownPageAudit = auditVideoTimeline({
      storyboard: unknownPage,
      targets: docTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(unknownPageAudit.hasErrors).toBe(true);
    expect(unknownPageAudit.diagnostics.some((d) => d.code === "UNKNOWN_PAGE_ID")).toBe(true);
    expectSolveFailsWith(unknownPage, "UNKNOWN_PAGE_ID");
  });
});

describe("action-target compatibility, unified draw, duplicate entrances & conflicts (Scenario 7)", () => {
  const docTargets = makeRichDocumentTargets();

  it("resolves unified draw cleanly across rule, multiScenarioLines, xyLines, stroke marks, callout, and diagram connectors", () => {
    const drawTargets: readonly ActionSpec[] = [
      { effect: "draw", target: target.node("divider") },
      { effect: "draw", target: target.node("c-lines") },
      { effect: "draw", target: target.node("c-xylines") },
      { effect: "draw", target: target.mark("c-timeline", { kind: "referenceLine", index: 0 }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "categoryLine" }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "growthArrow" }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "lineOverlay" }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "callout", index: 0 }) },
      { effect: "draw", target: target.mark("c-scatter", { kind: "callout" }, "leader") },
      { effect: "draw", target: target.mark("c-xylines", { kind: "referenceLine" }) },
      { effect: "draw", target: target.mark("c-xylines", { kind: "callout" }, "leader") },
      { effect: "draw", target: target.node("diag") },
    ];
    const sb = storyboard({
      scenes: [scene({ pageId: "p1", beats: [{ actions: drawTargets }] })],
    });
    const res = resolveStoryboard(sb, docTargets, VIDEO_PRESETS["1080p"]);
    expect(res.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    const xyLinesDraw = res.scenes[0]?.actions.find(
      (a) => a.action.effect === "draw" && a.resolvedTarget?.ownerNode?.id === "c-xylines",
    );
    expect(xyLinesDraw?.entranceItems.map((i) => i.chartPreset)).toEqual(["xyLines", "xyLines"]);

    // Explicit series stroke and individual diagram connector / bus branch draw targets also resolve cleanly
    const granularSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "draw", target: target.series("c-lines", 0) },
                { effect: "draw", target: target.series("c-lines", 1, "stroke") },
                { effect: "draw", target: target.series("c-xylines", "Vintage 24") },
                { effect: "draw", target: target.series("c-xylines", 1, "stroke") },
                { effect: "draw", target: target.diagramConnector("diag", 0) },
                {
                  effect: "draw",
                  target: target.diagramBusBranch("diag", { fromAnchor: "hub" }, "leaf-1"),
                },
                // Explicit entrance on auto-faded label yields without DUPLICATE_ENTRANCE
                { effect: "reveal", target: target.node("lbl-text") },
              ],
            },
          ],
        }),
      ],
    });
    const granularRes = resolveStoryboard(granularSb, docTargets, VIDEO_PRESETS["1080p"]);
    expect(granularRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // target.xyPoint stays scatter/bubble only and rejects xyLines
    const badXyPtRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "reveal",
                    target: target.xyPoint("c-xylines", { series: 0, point: 0 }),
                  },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(badXyPtRes.diagnostics.some((d) => d.code === "UNKNOWN_TARGET")).toBe(true);
  });

  it("rejects every incompatible action-target pairing with INCOMPATIBLE_ACTION_TARGET", () => {
    const badActions: readonly ActionSpec[] = [
      { effect: "revealChart", target: target.node("title") },
      { effect: "revealChart", target: target.node("hero-box") },
      { effect: "revealChart", target: target.chartRole("c-timeline", "data") },
      { effect: "revealChart", target: target.chartRole("c-timeline", "chrome") },
      { effect: "revealChart", target: target.chartRole("c-timeline", "mark") },
      { effect: "revealChart", target: target.mark("c-timeline", 0) },
      { effect: "revealChart", target: target.bar("c-timeline", 0, "shape") },
      { effect: "revealChart", target: target.series("c-lines", 0, "stroke") },
      // `order` is valid strictly on whole-chart grouped/stacked bar presets
      { effect: "revealChart", target: target.node("c-timeline"), order: "series" },
      { effect: "revealChart", target: target.node("c-hbars"), order: "category" },
      { effect: "revealChart", target: target.node("c-pie"), order: "series" },
      { effect: "revealChart", target: target.node("c-sankey"), order: "category" },
      { effect: "revealChart", target: target.series("c-grouped", 0), order: "series" },
      { effect: "revealChart", target: target.stackCategory("c-stacked", 0), order: "category" },
      { effect: "draw", target: target.node("title") },
      { effect: "draw", target: target.node("hero-box") },
      { effect: "draw", target: target.bar("c-timeline", 0) },
      { effect: "draw", target: target.node("tbl") },
      { effect: "draw", target: target.node("empty-diag") },
      { effect: "draw", target: target.mark("c-timeline", { kind: "band" }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "pointMarker" }) },
      { effect: "draw", target: target.mark("c-timeline", { kind: "callout", index: 0 }, "label") },
      { effect: "draw", target: target.series("c-lines", 0, "label") },
      { effect: "revealRows", target: target.node("c-timeline") },
      { effect: "highlight", target: target.chartRole("c-timeline", "data") },
      {
        effect: "highlight",
        target: target.diagramConnectorLabel("diag", { connector: 0, label: 0 }),
      },
    ];

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [{ actions: badActions }],
        }),
      ],
    });

    const result = resolveStoryboard(sb, docTargets, VIDEO_PRESETS["1080p"]);
    const incompat = result.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET");
    expect(incompat).toHaveLength(badActions.length);
  });

  it("detects duplicate entrances across container/leaf/alias/collection overlaps while permitting valid composite layering", () => {
    const duplicatePairs: readonly (readonly [ActionSpec, ActionSpec])[] = [
      [
        { effect: "revealChart", target: target.node("c-timeline") },
        { effect: "reveal", target: target.bar("c-timeline", 0) },
      ],
      [
        { effect: "revealChart", target: target.node("c-gtreemap") },
        { effect: "revealChart", target: target.tile("c-gtreemap", { group: 0, item: 1 }) },
      ],
      [
        { effect: "revealChart", target: target.node("c-sankey") },
        { effect: "revealChart", target: target.sankeyNode("c-sankey", "rev_a") },
      ],
      [
        { effect: "revealChart", target: target.node("c-sankey") },
        {
          effect: "revealChart",
          target: target.sankeyLink("c-sankey", { sourceId: "rev_a", targetId: "ebitda" }),
        },
      ],
      [
        { effect: "reveal", target: target.series("c-grouped", 0) },
        { effect: "reveal", target: target.groupedBar("c-grouped", { category: 0, series: 0 }) },
      ],
      [
        { effect: "reveal", target: target.sankeyStage("c-sankey", 0) },
        { effect: "reveal", target: target.sankeyNode("c-sankey", "rev_a") },
      ],
      [
        { effect: "reveal", target: target.node("lbl-text") },
        {
          effect: "reveal",
          target: target.diagramConnectorLabel("diag", { connector: 0, label: 0 }),
        },
      ],
      [
        { effect: "draw", target: target.diagramConnector("diag", 1) },
        { effect: "draw", target: target.diagramBusBranch("diag", 1, 0) },
      ],
      [
        { effect: "revealRows", target: target.node("tbl") },
        { effect: "reveal", target: target.tableColumn("tbl", 0) },
      ],
    ];

    for (const [first, second] of duplicatePairs) {
      const sb = storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [{ actions: [first] }, { actions: [second] }],
          }),
        ],
      });
      const res = resolveStoryboard(sb, docTargets, VIDEO_PRESETS["1080p"]);
      expect(res.diagnostics.some((d) => d.code === "DUPLICATE_ENTRANCE")).toBe(true);
    }

    // Valid composition: whole chart node reveal + mark draw + connector draw with explicit label entrance
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "reveal", target: target.node("c-timeline") },
                { effect: "draw", target: target.mark("c-timeline", { kind: "growthArrow" }) },
                { effect: "draw", target: target.diagramConnector("diag", 0) },
                { effect: "reveal", target: target.node("lbl-text") },
              ],
            },
          ],
        }),
      ],
    });
    const validRes = resolveStoryboard(validSb, docTargets, VIDEO_PRESETS["1080p"]);
    const errors = validRes.diagnostics.filter((d) => d.severity === "error");
    expect(errors).toEqual([]);
  });

  it("detects CONFLICTING_ACTION for same-beat duplicate highlight and emphasisBox attention actions", () => {
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "highlight", target: target.tableBodyRow("tbl", 0) },
                { effect: "highlight", target: target.tableBodyRow("tbl", 0), dimOpacity: 0.3 },
                { effect: "emphasisBox", target: target.node("hero-box") },
                { effect: "emphasisBox", target: target.node("hero-box"), strokeColor: "#2563EB" },
              ],
            },
          ],
        }),
      ],
    });

    const res = resolveStoryboard(sb, docTargets, VIDEO_PRESETS["1080p"]);
    const conflicts = res.diagnostics.filter((d) => d.code === "CONFLICTING_ACTION");
    expect(conflicts).toHaveLength(2);
  });

  it("collects INCOMPATIBLE_ACTION_TARGET and DUPLICATE_ENTRANCE in auditVideoTimeline and fails fast in solveVideoTimeline", () => {
    const incompatSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              pauseAfter: 1,
              actions: [
                { effect: "revealChart", target: target.node("c-pie"), order: "series" },
                { effect: "draw", target: target.node("hero-box") },
              ],
            },
          ],
        }),
      ],
    });
    const incompatAudit = auditVideoTimeline({
      storyboard: incompatSb,
      targets: docTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(incompatAudit.hasErrors).toBe(true);
    expect(
      incompatAudit.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(2);
    let incompatErr: unknown;
    try {
      solveVideoTimeline({
        storyboard: incompatSb,
        targets: docTargets,
        video: VIDEO_PRESETS["1080p"],
      });
    } catch (err: unknown) {
      incompatErr = err;
    }
    expect(incompatErr).toBeInstanceOf(F10Error);
    if (isF10Error(incompatErr)) {
      expect(incompatErr.code).toBe("INVALID_VALUE");
      expect(incompatErr.message).toContain("INCOMPATIBLE_ACTION_TARGET");
    }

    const dupSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              pauseAfter: 1,
              actions: [{ effect: "revealChart", target: target.node("c-timeline") }],
            },
            {
              pauseAfter: 1,
              actions: [{ effect: "reveal", target: target.bar("c-timeline", 0) }],
            },
          ],
        }),
      ],
    });
    const dupAudit = auditVideoTimeline({
      storyboard: dupSb,
      targets: docTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    expect(dupAudit.hasErrors).toBe(true);
    expect(dupAudit.diagnostics.filter((d) => d.code === "DUPLICATE_ENTRANCE")).toHaveLength(1);
    let dupErr: unknown;
    try {
      solveVideoTimeline({ storyboard: dupSb, targets: docTargets, video: VIDEO_PRESETS["1080p"] });
    } catch (err: unknown) {
      dupErr = err;
    }
    expect(dupErr).toBeInstanceOf(F10Error);
    if (isF10Error(dupErr)) {
      expect(dupErr.code).toBe("INVALID_VALUE");
      expect(dupErr.message).toContain("DUPLICATE_ENTRANCE");
    }
  });

  it("validates page-level highlight(target.node) and highlight({ rect }), multi-cutout allowance, duplicate conflicts, and incompatible targets", () => {
    const customTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "card-a", kind: "box", astPath: "card-a", rect: RECT },
            { id: "card-b", kind: "box", astPath: "card-b", rect: RECT },
            {
              id: "zero-w",
              kind: "box",
              astPath: "zero-w",
              rect: { x: 10, y: 10, width: 0, height: 40 },
            },
            {
              id: "zero-h",
              kind: "box",
              astPath: "zero-h",
              rect: { x: 10, y: 10, width: 40, height: 0 },
            },
          ],
          spans: [],
        },
      ],
    };

    // 1. Multiple distinct page-level highlights (nodes + rect) in one beat are allowed and suppress UNREFERENCED_TARGET
    const multiCutoutSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              durationSec: 1.0,
              actions: [
                { effect: "highlight", target: target.node("card-a"), padding: 6, radius: 8 },
                { effect: "highlight", target: target.node("card-b") },
                {
                  effect: "highlight",
                  rect: { x: 40, y: 80, width: 200, height: 100 },
                  padding: 4,
                  radius: 4,
                },
              ],
            },
          ],
        }),
      ],
    });
    const multiRes = resolveStoryboard(multiCutoutSb, customTargets, VIDEO_PRESETS["1080p"]);
    expect(multiRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(multiRes.unreferencedTargets.map((u) => u.nodeId)).toEqual(["zero-w", "zero-h"]);

    // 2. Same-beat duplicate node highlight or identical rect highlight emits CONFLICTING_ACTION
    const dupHighlightSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-dup-node",
              actions: [
                { effect: "highlight", target: target.node("card-a") },
                { effect: "highlight", target: target.node("card-a"), padding: 8 },
              ],
            },
            {
              id: "b-dup-rect",
              actions: [
                { effect: "highlight", rect: { x: 10, y: 20, width: 100, height: 50 } },
                { effect: "highlight", rect: { x: 10, y: 20, width: 100, height: 50 }, radius: 6 },
              ],
            },
          ],
        }),
      ],
    });
    const dupHighlightRes = resolveStoryboard(
      dupHighlightSb,
      customTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(dupHighlightRes.diagnostics.filter((d) => d.code === "CONFLICTING_ACTION")).toHaveLength(
      2,
    );

    // 3. Zero-area nodes emit INCOMPATIBLE_ACTION_TARGET
    const zeroAreaRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "highlight", target: target.node("zero-w") }] },
              { actions: [{ effect: "highlight", target: target.node("zero-h") }] },
            ],
          }),
        ],
      }),
      customTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      zeroAreaRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(2);

    // 4. chartRole & diagramConnectorLabel (both indexed and named elementId alias) emit INCOMPATIBLE_ACTION_TARGET
    const badTargetsRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [{ effect: "highlight", target: target.chartRole("c-timeline", "data") }],
              },
              {
                actions: [
                  {
                    effect: "highlight",
                    target: target.diagramConnectorLabel("diag", {
                      connector: 0,
                      label: { elementId: "lbl-text" },
                    }),
                  },
                ],
              },
              {
                actions: [
                  {
                    effect: "highlight",
                    target: target.diagramConnectorLabel("diag", { connector: 0, label: 0 }),
                  },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      badTargetsRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(3);
  });

  it("expands polymorphic revealChart across all 18 presets, 15 sub-targets, treemap layoutOrder, donut center guard, and chrome/mark composition", () => {
    // 1. All 18 presets accepted for whole-chart revealChart (plus donut without center)
    const allWholeChartActions: readonly ActionSpec[] = [
      { effect: "revealChart", target: target.node("c-timeline") },
      { effect: "revealChart", target: target.node("c-hbars") },
      { effect: "revealChart", target: target.node("c-grouped"), order: "series" },
      { effect: "revealChart", target: target.node("c-hgrouped"), order: "category" },
      { effect: "revealChart", target: target.node("c-stacked"), order: "series" },
      { effect: "revealChart", target: target.node("c-hstacked"), order: "category" },
      { effect: "revealChart", target: target.node("c-bridge") },
      { effect: "revealChart", target: target.node("c-lines") },
      { effect: "revealChart", target: target.node("c-xylines") },
      { effect: "revealChart", target: target.node("c-area") },
      { effect: "revealChart", target: target.node("c-ff") },
      { effect: "revealChart", target: target.node("c-scatter") },
      { effect: "revealChart", target: target.node("c-bubble") },
      { effect: "revealChart", target: target.node("c-pie") },
      { effect: "revealChart", target: target.node("c-donut") },
      { effect: "revealChart", target: target.node("c-donut-empty") },
      { effect: "revealChart", target: target.node("c-treemap") },
      { effect: "revealChart", target: target.node("c-gtreemap") },
      { effect: "revealChart", target: target.node("c-sankey") },
      // Chrome & mark explicit entrances compose without DUPLICATE_ENTRANCE
      { effect: "reveal", target: target.chartRole("c-timeline", "chrome") },
      { effect: "draw", target: target.mark("c-timeline", 0) },
      { effect: "reveal", target: target.chartRole("c-scatter", "mark") },
    ];

    const wholeRes = resolveStoryboard(
      storyboard({ scenes: [scene({ pageId: "p1", beats: [{ actions: allWholeChartActions }] })] }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(wholeRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    const scenePlan = wholeRes.scenes[0];
    expect(scenePlan).toBeDefined();
    const actionFor = (id: string) =>
      scenePlan?.actions.find(
        (a) => a.action.effect === "revealChart" && a.resolvedTarget?.ownerNode?.id === id,
      );

    // Flat treemap expands in visual layoutOrder: item 1 (rank 0) -> item 0 (rank 1)
    expect(
      actionFor("c-treemap")?.entranceItems.map((i) => [i.frameTarget, i.staggerSlot]),
    ).toEqual([
      [{ type: "chart", id: "c-treemap", target: { kind: "tile", itemIndex: 1 } }, 0],
      [{ type: "chart", id: "c-treemap", target: { kind: "tile", itemIndex: 0 } }, 1],
    ]);

    // Grouped treemap expands groups & child tiles in layoutOrder:
    // Group 1 (APAC, rank 0) -> Tile(1,0), then Group 0 (EMEA, rank 1) -> Tile(0,1) -> Tile(0,0)
    expect(
      actionFor("c-gtreemap")?.entranceItems.map((i) => [i.frameTarget, i.staggerSlot]),
    ).toEqual([
      [{ type: "chart", id: "c-gtreemap", target: { kind: "treemapGroup", groupIndex: 1 } }, 0],
      [
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 1, itemIndex: 0 } },
        1,
      ],
      [{ type: "chart", id: "c-gtreemap", target: { kind: "treemapGroup", groupIndex: 0 } }, 2],
      [
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 1 } },
        3,
      ],
      [
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 0 } },
        4,
      ],
    ]);

    // Donut with center appends DonutCenter @ slot K; donut without center omits DonutCenter
    expect(actionFor("c-donut")?.entranceItems.map((i) => [i.frameTarget, i.staggerSlot])).toEqual([
      [{ type: "chart", id: "c-donut", target: { kind: "slice", sliceIndex: 0 } }, 0],
      [{ type: "chart", id: "c-donut", target: { kind: "slice", sliceIndex: 1 } }, 1],
      [{ type: "chart", id: "c-donut", target: { kind: "donutCenter" } }, 2],
    ]);
    expect(
      actionFor("c-donut-empty")?.entranceItems.map((i) => [i.frameTarget, i.staggerSlot]),
    ).toEqual([
      [{ type: "chart", id: "c-donut-empty", target: { kind: "slice", sliceIndex: 0 } }, 0],
    ]);

    // Whole-chart revealChart collects autoChartMarks for charts with marks
    expect(actionFor("c-timeline")?.autoChartMarks).toHaveLength(9);
    expect(actionFor("c-scatter")?.autoChartMarks).toHaveLength(4);
    expect(actionFor("c-pie")?.autoChartMarks).toEqual([]);
    expect(actionFor("c-stacked")?.stackedCategoryOwners).toEqual([
      { ownerNodeId: "c-stacked", targetIndex: 0 },
    ]);
    expect(actionFor("c-hstacked")?.stackedCategoryOwners).toEqual([]);

    // 2. All 15 non-mark chart sub-target kinds accepted (part === undefined);
    //    target.treemapGroup expands into [TreemapGroup, ...visualOrderChildTiles];
    //    sub-target revealChart never collects autoChartMarks.
    const subTargetActions: readonly ActionSpec[] = [
      { effect: "revealChart", target: target.bar("c-timeline", 0) },
      { effect: "revealChart", target: target.groupedBar("c-grouped", { category: 0, series: 0 }) },
      {
        effect: "revealChart",
        target: target.stackedSegment("c-stacked", { category: 0, series: 0 }),
      },
      { effect: "revealChart", target: target.stackCategory("c-hstacked", 0) },
      { effect: "revealChart", target: target.bridgeStep("c-bridge", 0) },
      { effect: "revealChart", target: target.series("c-lines", 0) },
      { effect: "revealChart", target: target.series("c-area", 0) },
      { effect: "revealChart", target: target.range("c-ff", 0) },
      { effect: "revealChart", target: target.xyPoint("c-scatter", { series: 0, point: 0 }) },
      { effect: "revealChart", target: target.series("c-bubble", 0) },
      { effect: "revealChart", target: target.slice("c-pie", 0) },
      { effect: "revealChart", target: target.donutCenter("c-donut") },
      { effect: "revealChart", target: target.tile("c-treemap", 0) },
      { effect: "revealChart", target: target.treemapGroup("c-gtreemap", 0) },
      { effect: "revealChart", target: target.sankeyStage("c-sankey", 0) },
      {
        effect: "revealChart",
        target: target.sankeyLink("c-sankey", { sourceId: "rev_a", targetId: "ebitda" }),
      },
    ];
    const subRes = resolveStoryboard(
      storyboard({ scenes: [scene({ pageId: "p1", beats: [{ actions: subTargetActions }] })] }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(subRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    const gtmSub = subRes.scenes[0]?.actions.find(
      (a) => a.resolvedTarget?.ownerNode?.id === "c-gtreemap",
    );
    expect(gtmSub?.entranceItems.map((i) => [i.frameTarget, i.staggerSlot])).toEqual([
      [{ type: "chart", id: "c-gtreemap", target: { kind: "treemapGroup", groupIndex: 0 } }, 0],
      [
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 1 } },
        1,
      ],
      [
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 0 } },
        2,
      ],
    ]);
    for (const act of subRes.scenes[0]?.actions ?? []) {
      expect(act.autoChartMarks).toEqual([]);
    }

    // Standalone sankeyNode sub-target also accepted cleanly
    const skNodeRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyNode("c-sankey", "rev_a") },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(skNodeRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
  });

  it("validates zoom node/rect targets, unreferenced suppression, non-node rejection, and same-beat singleton conflict (Scenario 5)", () => {
    // 1. Valid target.node(id) marks id referenced (suppressing UNREFERENCED_TARGET) & explicit in-bounds rect passes.
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            { actions: [{ effect: "zoom", target: target.node("hero-box") }] },
            {
              actions: [
                {
                  effect: "zoom",
                  rect: { x: 100, y: 60, width: 400, height: 225 },
                  paddingPt: 0,
                },
              ],
            },
          ],
        }),
      ],
    });
    const validRes = resolveStoryboard(validSb, docTargets, VIDEO_PRESETS["1080p"]);
    expect(validRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(validRes.unreferencedTargets.some((u) => u.nodeId === "hero-box")).toBe(false);

    // 2. Unsupported zoom selectors (explicit chart part, chartRole, diagramConnector, diagramBusBranch) emit INCOMPATIBLE_ACTION_TARGET.
    const unsupportedZooms: readonly ActionSpec[] = [
      { effect: "zoom", target: target.bar("c-timeline", 0, "shape") },
      { effect: "zoom", target: target.chartRole("c-timeline", "data") },
      { effect: "zoom", target: target.diagramConnector("diag", 0) },
      { effect: "zoom", target: target.diagramBusBranch("diag", { fromAnchor: "hub" }, 0) },
    ];
    const unsupportedRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: unsupportedZooms.map((a) => ({ actions: [a] })),
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      unsupportedRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(unsupportedZooms.length);

    // 2b. Track 2 sub-target & multi-target zoom selectors resolve cleanly with page-space rects,
    //     while empty targets[] and zero-area sub-targets emit INCOMPATIBLE_ACTION_TARGET (Scenario 5).
    const supportedSubTargetZooms: readonly ActionSpec[] = [
      { effect: "zoom", target: target.diagramAnchor("diag", "a") },
      { effect: "zoom", target: target.tableHeaderRow("tbl", 0) },
      { effect: "zoom", target: target.tableBodyRow("tbl", "EBITDA") },
      { effect: "zoom", target: target.tableColumn("tbl", "FY26E") },
      { effect: "zoom", target: target.tableCell("tbl", { row: "Revenue", column: "FY26E" }) },
      { effect: "zoom", target: target.listItem("lst", 0) },
      {
        effect: "zoom",
        target: target.diagramConnectorLabel("diag", {
          connector: 0,
          label: { elementId: "lbl-text" },
        }),
      },
      {
        effect: "zoom",
        target: target.diagramConnectorLabel("diag", { connector: 0, label: 1 }),
      },
      {
        effect: "zoom",
        targets: [target.diagramAnchor("diag", "a"), target.diagramAnchor("diag", "b")],
      },
    ];
    const supportedZoomRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: supportedSubTargetZooms.map((a) => ({ actions: [a] })),
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(supportedZoomRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    const badSubTargetZoomRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "zoom", targets: [] }] },
              { actions: [{ effect: "highlight", targets: [] }] },
              {
                actions: [{ effect: "zoom", target: target.diagramAnchor("diag", "zero-anchor") }],
              },
              {
                actions: [
                  {
                    effect: "zoom",
                    targets: [
                      target.diagramAnchor("diag", "a"),
                      target.diagramAnchor("diag", "zero-anchor"),
                    ],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      badSubTargetZoomRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(4);

    // 3. Zero-area node and out-of-page-bounds explicit rect emit INCOMPATIBLE_ACTION_TARGET.
    const customTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "ok-card",
              kind: "box",
              astPath: "ok",
              rect: { x: 40, y: 40, width: 200, height: 100 },
            },
            {
              id: "zero-w",
              kind: "box",
              astPath: "zw",
              rect: { x: 40, y: 40, width: 0, height: 100 },
            },
            {
              id: "zero-h",
              kind: "box",
              astPath: "zh",
              rect: { x: 40, y: 40, width: 100, height: 0 },
            },
          ],
          spans: [],
        },
      ],
    };

    const boundsAndZeroRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "zoom", target: target.node("zero-w") }] },
              { actions: [{ effect: "zoom", target: target.node("zero-h") }] },
              { actions: [{ effect: "zoom", rect: { x: 960, y: 0, width: 1, height: 10 } }] },
              { actions: [{ effect: "zoom", rect: { x: 0, y: 540, width: 10, height: 1 } }] },
              { actions: [{ effect: "zoom", rect: { x: 500, y: 0, width: 461, height: 100 } }] },
              { actions: [{ effect: "zoom", rect: { x: 0, y: 300, width: 100, height: 241 } }] },
            ],
          }),
        ],
      }),
      customTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      boundsAndZeroRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(6);

    // 4. Two zooms in the same beat -> CONFLICTING_ACTION.
    const conflictRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "zoom", target: target.node("ok-card") },
                  { effect: "zoom", rect: { x: 10, y: 10, width: 200, height: 100 } },
                ],
              },
            ],
          }),
        ],
      }),
      customTargets,
      VIDEO_PRESETS["1080p"],
    );
    const conflicts = conflictRes.diagnostics.filter(
      (d) => d.code === "CONFLICTING_ACTION" && d.severity === "error",
    );
    expect(conflicts).toHaveLength(1);
  });

  it("resolves Track 2 tableCell (with colSpan canonicalization), diagramAnchor (with elementId aliasing), and window-overlap-aware CONFLICTING_ACTION (Scenarios 2, 3 & 5)", () => {
    const nodeById = new Map<string, NodeTargetInfo>(
      (docTargets.pages[0]?.nodes ?? []).map((n) => [n.id, n]),
    );
    // 1. tableCell canonicalizes colSpan > 1 columns to owning cell.colStart
    const spannedRes = resolveTargetSelector(
      target.tableCell("tbl", { row: "SECTION", column: "FY26E" }),
      nodeById,
    );
    expect(spannedRes).toMatchObject({
      ok: true,
      selectorType: "tableCell",
      frameTarget: { type: "tableCell", id: "tbl", section: "body", rowIndex: 2, colIndex: 0 },
      rect: { x: 0, y: 45, width: 100, height: 15 },
    });

    const headerCellRes = resolveTargetSelector(
      target.tableCell("tbl", { section: "header", row: 0, column: "FY26E" }),
      nodeById,
    );
    expect(headerCellRes).toMatchObject({
      ok: true,
      selectorType: "tableCell",
      frameTarget: { type: "tableCell", id: "tbl", section: "header", rowIndex: 0, colIndex: 1 },
      rect: { x: 50, y: 0, width: 50, height: 15 },
    });

    // 2. diagramAnchor with elementId canonicalizes to { type: "node", id } while preserving selectorType & diagramAnchorName
    const aliasedAnchor = resolveTargetSelector(target.diagramAnchor("diag", "b"), nodeById);
    expect(aliasedAnchor).toMatchObject({
      ok: true,
      selectorType: "diagramAnchor",
      diagramAnchorName: "b",
      frameTarget: { type: "node", id: "hero-box" },
      rect: { x: 50, y: 0, width: 40, height: 20 },
    });
    const plainAnchor = resolveTargetSelector(target.diagramAnchor("diag", "childA"), nodeById);
    expect(plainAnchor).toMatchObject({
      ok: true,
      selectorType: "diagramAnchor",
      diagramAnchorName: "childA",
      frameTarget: { type: "diagramAnchor", id: "diag", anchor: "childA" },
      rect: { x: 5, y: 30, width: 40, height: 20 },
    });

    // Aliased diagramAnchor must NOT masquerade as whole-diagram `draw`
    const badDrawOnAlias = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [{ actions: [{ effect: "draw", target: target.diagramAnchor("diag", "b") }] }],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      badDrawOnAlias.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(1);

    // Targeting aliased diagramAnchor marks BOTH diagram and alias node referenced
    const aliasRefRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "highlight", target: target.diagramAnchor("diag", "b") }] },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(aliasRefRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(aliasRefRes.unreferencedTargets.some((u) => u.nodeId === "diag")).toBe(false);
    expect(aliasRefRes.unreferencedTargets.some((u) => u.nodeId === "hero-box")).toBe(false);

    // 3. Disjoint A -> B -> A windows ([0, 0.33), [0.33, 0.66), [0.66, nextBeat)) succeed cleanly (Scenario 2)
    const disjointRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "highlight", target: target.node("title"), at: 0, untilAt: 0.33 },
                  { effect: "highlight", target: target.node("hero-box"), at: 0.33, untilAt: 0.66 },
                  {
                    effect: "highlight",
                    target: target.node("title"),
                    at: 0.66,
                    until: "nextBeat",
                  },
                  { effect: "emphasisBox", target: target.node("title"), at: 0, untilAt: 0.4 },
                  {
                    effect: "emphasisBox",
                    target: target.node("title"),
                    at: 0.4,
                    until: "nextBeat",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(disjointRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // 4. Overlapping fractional windows, delaySec + fractional on same target, and two columns of one colSpan cell conflict
    const overlapRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "highlight", target: target.node("title"), at: 0, untilAt: 0.6 },
                  { effect: "highlight", target: target.node("title"), at: 0.5, until: "nextBeat" },
                ],
              },
              {
                actions: [
                  { effect: "highlight", target: target.node("title"), delaySec: 0 },
                  { effect: "highlight", target: target.node("title"), at: 0.5, until: "nextBeat" },
                ],
              },
              {
                actions: [
                  {
                    effect: "highlight",
                    targets: [
                      target.tableCell("tbl", { row: "SECTION", column: 0 }),
                      target.tableCell("tbl", { row: "SECTION", column: 1 }),
                    ],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(overlapRes.diagnostics.filter((d) => d.code === "CONFLICTING_ACTION")).toHaveLength(3);
  });

  it("Scenario 8: resolves target.span across emphasisBox/highlight/zoom, supports mixed node+span & unnamed owners, and rejects unknown, empty-rect, or entrance span targets", () => {
    const spanTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 612, height: 792 },
          nodes: [
            {
              id: "thesis-block",
              kind: "stack",
              astPath: "pages[0].root",
              rect: { x: 32, y: 80, width: 260, height: 140 },
            },
            {
              id: "rating-card",
              kind: "box",
              astPath: "pages[0].root.children[1]",
              rect: { x: 320, y: 80, width: 180, height: 120 },
            },
          ],
          spans: [
            {
              id: "backlog-phrase",
              astPath: "pages[0].root.children[0].runs[1]",
              ownerNodeId: "thesis-block",
              text: "$4.1B contracted backlog",
              rects: [
                { x: 180, y: 100, width: 100, height: 10 },
                { x: 32, y: 114, width: 90, height: 10 },
              ],
            },
            {
              id: "orphan-span",
              astPath: "pages[0].root.children[2].runs[0]",
              text: "unnamed parent phrase",
              rects: [{ x: 32, y: 260, width: 140, height: 10 }],
            },
            {
              id: "empty-span",
              astPath: "pages[0].root.children[0].runs[2]",
              ownerNodeId: "thesis-block",
              text: "",
              rects: [],
            },
          ],
        },
      ],
    };

    // 1. Valid emphasisBox, highlight (single, targets[], mixed node+span with padding/radius),
    //    and zoom (single & targets[]) on both owned and unnamed-owner spans.
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "emphasisBox", target: target.span("backlog-phrase"), style: "wash" },
                {
                  effect: "highlight",
                  targets: [target.node("rating-card"), target.span("backlog-phrase")],
                  padding: 3,
                  radius: 2,
                },
                { effect: "zoom", target: target.span("backlog-phrase") },
              ],
            },
            {
              actions: [
                { effect: "highlight", target: target.span("orphan-span") },
                { effect: "emphasisBox", target: target.span("orphan-span"), style: "underline" },
                {
                  effect: "zoom",
                  targets: [target.span("backlog-phrase"), target.span("orphan-span")],
                },
              ],
            },
          ],
        }),
      ],
    });
    const validRes = resolveStoryboard(validSb, spanTargets, VIDEO_PRESETS["1080p"]);
    expect(validRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    // Both rating-card and backlog-phrase's ownerNodeId ("thesis-block") are marked referenced.
    expect(validRes.unreferencedTargets).toEqual([]);

    // Verify union bbox of 2-line span is computed correctly: x:[32..280], y:[100..124]
    const zoomAct = validRes.scenes[0]?.actions.find(
      (a) => a.beatIndex === 0 && a.action.effect === "zoom",
    );
    expect(
      zoomAct?.resolvedTarget !== undefined && zoomAct.resolvedTarget.selectorType !== "sankeyPath"
        ? zoomAct.resolvedTarget.rect
        : undefined,
    ).toEqual({ x: 32, y: 100, width: 248, height: 24 });
    // Unnamed-owner span leaves ownerNode undefined.
    const orphanAct = validRes.scenes[0]?.actions.find(
      (a) => a.beatIndex === 1 && a.action.effect === "emphasisBox",
    );
    expect(orphanAct?.resolvedTarget?.ownerNode).toBeUndefined();

    // 2. Unknown span ID emits UNKNOWN_TARGET; all 4 entrances and empty-rect spans emit INCOMPATIBLE_ACTION_TARGET.
    const invalidRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "emphasisBox", target: target.span("does-not-exist"), style: "wash" },
                  { effect: "reveal", target: target.span("backlog-phrase") },
                  { effect: "revealRows", target: target.span("backlog-phrase") },
                  { effect: "revealChart", target: target.span("backlog-phrase") },
                  { effect: "draw", target: target.span("backlog-phrase") },
                  { effect: "emphasisBox", target: target.span("empty-span"), style: "wash" },
                  { effect: "highlight", target: target.span("empty-span") },
                  { effect: "zoom", target: target.span("empty-span") },
                ],
              },
            ],
          }),
        ],
      }),
      spanTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(invalidRes.diagnostics.filter((d) => d.code === "UNKNOWN_TARGET")).toHaveLength(1);
    expect(
      invalidRes.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
    ).toHaveLength(7);
  });

  it("enforces window-overlap-aware CONFLICTING_ACTION for intra-beat zoom pans (Intra-beat Zoom Scenario 2)", () => {
    // 1. Disjoint fractional zoom windows in one beat emit 0 CONFLICTING_ACTION errors:
    //    - 3 abutting stops [0, 0.35), [0.35, 0.68), [0.68, nextBeat)
    //    - omitted `at` defaulting to 0 when `untilAt` is set
    //    - out-of-order action order ([0.68, sceneEnd), [0, 0.35), [0.35, 0.68))
    //    - gapped disjoint windows ([0, 0.3) and [0.7, nextBeat))
    const validRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "zoom",
                    rect: { x: 0, y: 0, width: 300, height: 200 },
                    at: 0,
                    untilAt: 0.35,
                  },
                  {
                    effect: "zoom",
                    rect: { x: 200, y: 0, width: 300, height: 200 },
                    at: 0.35,
                    untilAt: 0.68,
                  },
                  {
                    effect: "zoom",
                    rect: { x: 400, y: 0, width: 300, height: 200 },
                    at: 0.68,
                    until: "nextBeat",
                  },
                ],
              },
              {
                actions: [
                  { effect: "zoom", target: target.node("title"), untilAt: 0.5 },
                  { effect: "zoom", target: target.node("hero-box"), at: 0.5 },
                ],
              },
              {
                actions: [
                  { effect: "zoom", target: target.node("hero-box"), at: 0.68, until: "sceneEnd" },
                  { effect: "zoom", target: target.node("title"), at: 0, untilAt: 0.35 },
                  {
                    effect: "zoom",
                    target: target.diagramAnchor("diag", "a"),
                    at: 0.35,
                    untilAt: 0.68,
                  },
                ],
              },
              {
                actions: [
                  { effect: "zoom", target: target.node("title"), at: 0, untilAt: 0.3 },
                  { effect: "zoom", target: target.node("hero-box"), at: 0.7, until: "nextBeat" },
                ],
              },
            ],
          }),
        ],
      }),
      docTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(validRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(validRes.scenes[0]?.actions.filter((a) => a.action.effect === "zoom")).toHaveLength(10);

    // 2. Overlapping / contradictory same-beat zoom combinations each emit CONFLICTING_ACTION (severity: "error")
    const conflictingBeats: readonly {
      readonly label: string;
      readonly actions: readonly ActionSpec[];
    }[] = [
      {
        label: "two untimed zooms",
        actions: [
          { effect: "zoom", target: target.node("title") },
          { effect: "zoom", target: target.node("hero-box") },
        ],
      },
      {
        label: "overlapping fractional windows [0, 0.6) and [0.5, nextBeat)",
        actions: [
          { effect: "zoom", target: target.node("title"), at: 0, untilAt: 0.6 },
          { effect: "zoom", target: target.node("hero-box"), at: 0.5, until: "nextBeat" },
        ],
      },
      {
        label: "duplicate at",
        actions: [
          { effect: "zoom", target: target.node("title"), at: 0.3, untilAt: 0.5 },
          { effect: "zoom", target: target.node("hero-box"), at: 0.3, untilAt: 0.7 },
        ],
      },
      {
        label: "omitted untilAt on earlier stop followed by later at",
        actions: [
          { effect: "zoom", target: target.node("title"), at: 0 },
          { effect: "zoom", target: target.node("hero-box"), at: 0.5 },
        ],
      },
      {
        label: "explicit until: sceneEnd followed by later at",
        actions: [
          { effect: "zoom", target: target.node("title"), at: 0, until: "sceneEnd" },
          { effect: "zoom", target: target.node("hero-box"), at: 0.5 },
        ],
      },
      {
        label: "delaySec: 0 mixed with at: 0.5",
        actions: [
          { effect: "zoom", target: target.node("title"), delaySec: 0 },
          { effect: "zoom", target: target.node("hero-box"), at: 0.5 },
        ],
      },
      {
        label: "at: 0.5 mixed with delaySec: 0 (reverse order)",
        actions: [
          { effect: "zoom", target: target.node("hero-box"), at: 0.5 },
          { effect: "zoom", target: target.node("title"), delaySec: 0 },
        ],
      },
      {
        label: "two delaySec zooms",
        actions: [
          { effect: "zoom", target: target.node("title"), delaySec: 0 },
          { effect: "zoom", target: target.node("hero-box"), delaySec: 0.5 },
        ],
      },
    ];

    for (const tc of conflictingBeats) {
      const res = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: tc.actions }] })],
        }),
        docTargets,
        VIDEO_PRESETS["1080p"],
      );
      const conflicts = res.diagnostics.filter(
        (d) => d.code === "CONFLICTING_ACTION" && d.severity === "error",
      );
      expect(conflicts, tc.label).toHaveLength(1);
    }
  });

  it("validates target.svgElement resolution, SVG draw/attention compatibility, and entrance overlap lattice (Scenario 7)", () => {
    const svgTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "cover",
          size: { width: 960, height: 540 },
          spans: [
            {
              id: "sub-span",
              ownerNodeId: "title",
              astPath: "pages[0].root.children[0].runs[0]",
              text: "Oceanic",
              rects: [{ x: 40, y: 20, width: 120, height: 24 }],
            },
          ],
          nodes: [
            {
              id: "title",
              kind: "text",
              astPath: "pages[0].root.children[0]",
              rect: { x: 40, y: 20, width: 400, height: 32 },
            },
            {
              id: "divider",
              kind: "rule",
              astPath: "pages[0].root.children[1]",
              rect: { x: 40, y: 60, width: 400, height: 2 },
            },
            {
              id: "photo",
              kind: "image",
              astPath: "pages[0].root.children[2]",
              rect: { x: 40, y: 80, width: 120, height: 80 },
              detail: { type: "image", format: "png" },
            },
            {
              id: "hero-svg",
              kind: "image",
              astPath: "pages[0].root.children[3]",
              rect: { x: 200, y: 80, width: 600, height: 400 },
              detail: {
                type: "image",
                format: "svg",
                svgElements: [
                  {
                    id: "outer",
                    kind: "group",
                    rect: { x: 220, y: 100, width: 300, height: 200 },
                  },
                  {
                    id: "coast",
                    kind: "path",
                    rect: { x: 220, y: 100, width: 200, height: 80 },
                    parentId: "outer",
                  },
                  {
                    id: "beacon-a",
                    kind: "group",
                    rect: { x: 350, y: 180, width: 30, height: 30 },
                    parentId: "outer",
                  },
                  {
                    id: "bathy",
                    kind: "group",
                    rect: { x: 540, y: 120, width: 180, height: 140 },
                  },
                  {
                    id: "clipped-out",
                    kind: "path",
                    rect: { x: 0, y: 0, width: 0, height: 0 },
                  },
                ],
                duplicateSvgIds: ["dup-id"],
              },
            },
          ],
        },
      ],
    };

    // 1. Valid SVG node & svgElement actions solve with zero errors
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "cover",
          beats: [
            {
              durationSec: 2,
              actions: [
                {
                  effect: "draw",
                  target: target.svgElement("hero-svg", "coast"),
                  fillMode: "traceThenFill",
                  order: "sequential",
                },
                {
                  effect: "reveal",
                  target: target.svgElement("hero-svg", "bathy"),
                  from: "none",
                },
                {
                  effect: "draw",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  fillMode: "fade",
                  order: "parallel",
                },
                {
                  effect: "highlight",
                  targets: [
                    target.node("title"),
                    target.span("sub-span"),
                    target.svgElement("hero-svg", "beacon-a"),
                  ],
                  padding: 4,
                  radius: 4,
                },
                {
                  effect: "emphasisBox",
                  target: target.svgElement("hero-svg", "beacon-a"),
                },
                {
                  effect: "zoom",
                  targets: [target.svgElement("hero-svg", "coast"), target.node("title")],
                },
              ],
            },
          ],
        }),
      ],
    });
    const validRes = resolveStoryboard(validSb, svgTargets, VIDEO_PRESETS["1080p"]);
    expect(validRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // Whole-SVG draw with options also resolves cleanly
    const wholeSvgRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "cover",
            beats: [
              {
                durationSec: 1.5,
                actions: [
                  {
                    effect: "draw",
                    target: target.node("hero-svg"),
                    fillMode: "traceThenFill",
                    order: "parallel",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      svgTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(wholeSvgRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // 2. UNKNOWN_TARGET & AMBIGUOUS_TARGET diagnostics
    const unknownCases: readonly ActionSpec[] = [
      { effect: "reveal", target: target.svgElement("hero-svg", "missing") },
      { effect: "reveal", target: target.svgElement("photo", "layer") },
      { effect: "reveal", target: target.svgElement("title", "layer") },
    ];
    for (const action of unknownCases) {
      const res = resolveStoryboard(
        storyboard({ scenes: [scene({ pageId: "cover", beats: [{ actions: [action] }] })] }),
        svgTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(res.diagnostics.some((d) => d.code === "UNKNOWN_TARGET")).toBe(true);
    }

    const dupRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "cover",
            beats: [
              { actions: [{ effect: "reveal", target: target.svgElement("hero-svg", "dup-id") }] },
            ],
          }),
        ],
      }),
      svgTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(dupRes.diagnostics.some((d) => d.code === "AMBIGUOUS_TARGET")).toBe(true);

    // 3. INCOMPATIBLE_ACTION_TARGET diagnostics
    const incompatCases: readonly ActionSpec[] = [
      { effect: "draw", target: target.node("photo") },
      { effect: "draw", target: target.node("divider"), fillMode: "fade" },
      { effect: "draw", target: target.node("divider"), order: "parallel" },
      { effect: "highlight", target: target.svgElement("hero-svg", "clipped-out") },
      { effect: "emphasisBox", target: target.svgElement("hero-svg", "clipped-out") },
      { effect: "zoom", target: target.svgElement("hero-svg", "clipped-out") },
    ];
    for (const action of incompatCases) {
      const res = resolveStoryboard(
        storyboard({ scenes: [scene({ pageId: "cover", beats: [{ actions: [action] }] })] }),
        svgTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(
        res.diagnostics.some((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
        JSON.stringify(action),
      ).toBe(true);
    }

    // 4. DUPLICATE_ENTRANCE for (node, svgElement) and (ancestor svgElement, descendant svgElement)
    const overlapPairs: readonly (readonly [ActionSpec, ActionSpec])[] = [
      [
        { effect: "draw", target: target.node("hero-svg") },
        { effect: "reveal", target: target.svgElement("hero-svg", "coast") },
      ],
      [
        { effect: "reveal", target: target.svgElement("hero-svg", "outer") },
        { effect: "draw", target: target.svgElement("hero-svg", "beacon-a") },
      ],
      [
        { effect: "draw", target: target.svgElement("hero-svg", "coast") },
        { effect: "reveal", target: target.svgElement("hero-svg", "outer") },
      ],
    ];
    for (const [a, b] of overlapPairs) {
      const res = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "cover", beats: [{ actions: [a] }, { actions: [b] }] })],
        }),
        svgTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(res.diagnostics.some((d) => d.code === "DUPLICATE_ENTRANCE")).toBe(true);
    }
  });

  it("resolves target.sankeyPath, enforces compatibility matrix, DAG-frontier anchor skipping, multi-target entrances, and highlight deduplication (Scenarios 3-7)", () => {
    // Rich branching & merging Sankey DAG with skip-stage links and duplicate label for ambiguity tests
    const dagTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "card-a", kind: "box", astPath: "a", rect: RECT },
            { id: "card-b", kind: "box", astPath: "b", rect: RECT },
            {
              id: "divider",
              kind: "rule",
              astPath: "div",
              rect: { x: 0, y: 10, width: 400, height: 2 },
            },
            {
              id: "art",
              kind: "image",
              astPath: "art",
              rect: RECT,
              detail: {
                type: "image",
                format: "svg",
                svgElements: [
                  { id: "ring", kind: "path", rect: { x: 10, y: 10, width: 40, height: 40 } },
                  { id: "dot", kind: "path", rect: { x: 60, y: 10, width: 10, height: 10 } },
                ],
              },
            },
            {
              id: "tbl",
              kind: "table",
              astPath: "tbl",
              rect: RECT,
              detail: {
                type: "table",
                headerRows: [{ index: 0, firstCellText: "Metric", rect: RECT, cells: [] }],
                bodyRows: [
                  { index: 0, kind: "data", firstCellText: "Rev", rect: RECT, cells: [] },
                  { index: 1, kind: "data", firstCellText: "GP", rect: RECT, cells: [] },
                ],
                columns: [{ index: 0, headerText: "Metric", rect: RECT }],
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
                  { index: 0, depth: 0, text: "First bullet", rect: RECT },
                  { index: 1, depth: 0, text: "Second bullet", rect: RECT },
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
                  { name: "a", rect: RECT },
                  { name: "b", rect: RECT },
                ],
                connectors: [
                  {
                    index: 0,
                    kind: "edge",
                    fromAnchor: "a",
                    toAnchor: "b",
                    labels: [{ index: 0, elementId: "conn-lbl", rect: RECT }],
                  },
                ],
              },
            },
            { id: "conn-lbl", kind: "text", astPath: "conn-lbl", rect: RECT },
            {
              id: "bars",
              kind: "chart",
              astPath: "bars",
              rect: RECT,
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
              rect: RECT,
              detail: {
                type: "chart",
                preset: "stackedTimelineBars",
                categories: ["Q1"],
                series: ["A", "B"],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Goal" }],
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
                    label: "Goal",
                    hasShape: true,
                    hasLabel: true,
                  },
                ],
              },
            },
            {
              id: "gtm",
              kind: "chart",
              astPath: "gtm",
              rect: RECT,
              detail: {
                type: "chart",
                preset: "groupedTreemap",
                categories: [],
                series: ["G0"],
                marks: [],
                targets: [
                  {
                    target: { kind: "treemapGroup", groupIndex: 0 },
                    label: "G0",
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                  },
                  {
                    target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                    label: "T0",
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
              rect: RECT,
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
                    label: "Revenue",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 60, y: 120, width: 32, height: 140 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "alt" },
                    label: "Alt In",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 60, y: 280, width: 32, height: 90 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "Gross Profit",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 220, y: 140, width: 32, height: 120 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "ebitda" },
                    label: "EBITDA",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 380, y: 150, width: 32, height: 100 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rd" },
                    label: "Opex",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 380, y: 270, width: 32, height: 60 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "sga" },
                    label: "Opex",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 380, y: 340, width: 32, height: 50 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "fcf" },
                    label: "FCF",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 540, y: 160, width: 32, height: 70 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "tax" },
                    label: "Tax",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 540, y: 250, width: 32, height: 50 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 92, y: 130, width: 128, height: 110 },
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
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "ebitda" },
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

    const dagNodeMap = new Map((dagTargets.pages[0]?.nodes ?? []).map((n) => [n.id, n]));

    // --- Scenario 3: target.sankeyPath resolution (adjacent, skip-stage, labels, errors) ---
    const adjRes = resolveTargetSelector(
      target.sankeyPath("sk", ["rev", { label: "Gross Profit" }, { nodeId: "ebitda" }, "fcf"]),
      dagNodeMap,
    );
    expect(adjRes.ok).toBe(true);
    if (adjRes.ok && adjRes.selectorType === "sankeyPath") {
      expect(adjRes.ownerNode.id).toBe("sk");
      expect(adjRes.nodeIds).toEqual(["rev", "gp", "ebitda", "fcf"]);
      expect(adjRes.pathTargets).toEqual([
        { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "rev" } },
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
        },
        { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "gp" } },
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "gp", targetId: "ebitda" },
        },
        { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "ebitda" } },
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "ebitda", targetId: "fcf" },
        },
        { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "fcf" } },
      ]);
    }

    // Skip-stage link (`rev -> ebitda -> fcf`) resolves cleanly
    const skipRes = resolveTargetSelector(
      target.sankeyPath("sk", ["rev", "ebitda", "fcf"]),
      dagNodeMap,
    );
    expect(skipRes.ok).toBe(true);
    if (skipRes.ok && skipRes.selectorType === "sankeyPath") {
      expect(skipRes.nodeIds).toEqual(["rev", "ebitda", "fcf"]);
      expect(skipRes.pathTargets).toHaveLength(5);
    }

    // UNKNOWN_TARGET cases: non-Sankey chart, non-chart, unknown node/label, missing/reversed/self link
    for (const sel of [
      target.sankeyPath("bars", ["Q1", "Q2"]),
      target.sankeyPath("card-a", ["a", "b"]),
      target.sankeyPath("sk", ["missing", "gp"]),
      target.sankeyPath("sk", ["rev", { label: "Nope" }]),
      target.sankeyPath("sk", ["rev", "rd"]), // missing consecutive link
      target.sankeyPath("sk", ["gp", "rev"]), // reversed edge
      target.sankeyPath("sk", ["rev", "rev"]), // self edge
    ]) {
      const r = resolveTargetSelector(sel, dagNodeMap);
      expect(r.ok).toBe(false);
      if (!r.ok) {
        expect(r.code).toBe("UNKNOWN_TARGET");
      }
    }

    // AMBIGUOUS_TARGET for duplicate Sankey node label ("Opex" matches both rd and sga)
    const ambRes = resolveTargetSelector(
      target.sankeyPath("sk", ["gp", { label: "Opex" }]),
      dagNodeMap,
    );
    expect(ambRes.ok).toBe(false);
    if (!ambRes.ok) {
      expect(ambRes.code).toBe("AMBIGUOUS_TARGET");
    }

    // --- Scenario 4: target.sankeyPath action compatibility matrix ---
    const validPath = target.sankeyPath("sk", ["rev", "gp"]);
    for (const effect of ["revealChart", "reveal", "highlight", "zoom"] as const) {
      const okRes = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: [{ effect, target: validPath }] }] })],
        }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(
        okRes.diagnostics.filter((d) => d.severity === "error"),
        effect,
      ).toEqual([]);
    }
    for (const effect of ["draw", "revealRows", "emphasisBox"] as const) {
      const badRes = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: [{ effect, target: validPath }] }] })],
        }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(
        badRes.diagnostics.some((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
        effect,
      ).toBe(true);
    }

    // --- Scenario 5: targets[] on all 4 entrances (empty, heterogeneous, option guards, intra-action dupes) ---
    for (const effect of ["reveal", "revealRows", "revealChart", "draw"] as const) {
      const emptyRes = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: [{ effect, targets: [] }] }] })],
        }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(
        emptyRes.diagnostics.some((d) => d.code === "INCOMPATIBLE_ACTION_TARGET"),
        `${effect} empty targets`,
      ).toBe(true);
    }

    // Heterogeneous draw.targets[] + per-item metadata + running autoConnectorLabels slot & ownerNodeId
    const heteroDrawRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "draw",
                    targets: [
                      target.node("divider"),
                      target.svgElement("art", "ring"),
                      target.mark("bars", { kind: "callout", index: 0 }),
                      target.diagramConnector("diag", 0),
                    ],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      dagTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(heteroDrawRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    const hdAct = heteroDrawRes.scenes[0]?.actions[0];
    expect(
      hdAct?.entranceItems.map((i) => [
        i.ownerNodeId,
        i.staggerSlot,
        i.targetIndex,
        i.chartMarkKind,
      ]),
    ).toEqual([
      ["divider", 0, 0, undefined],
      ["art", 1, 1, undefined],
      ["bars", 2, 2, "callout"],
      ["diag", 3, 3, undefined],
    ]);
    expect(hdAct?.autoConnectorLabels).toEqual([
      {
        frameTarget: { type: "node", id: "conn-lbl" },
        targetKey: frameTargetKey({ type: "node", id: "conn-lbl" }),
        ownerNodeId: "diag",
        labelElementId: "conn-lbl",
        staggerSlot: 3,
      },
    ]);

    // Multi-target revealRows.targets[] advances sequential staggerSlot across rows and list items
    const multiRowsRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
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
      dagTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(multiRowsRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(
      multiRowsRes.scenes[0]?.actions[0]?.entranceItems.map((i) => [
        i.ownerNodeId,
        i.staggerSlot,
        i.targetIndex,
        i.frameTarget,
      ]),
    ).toEqual([
      ["tbl", 0, 0, { type: "tableBodyRow", id: "tbl", index: 0 }],
      ["tbl", 1, 1, { type: "tableBodyRow", id: "tbl", index: 1 }],
      ["lst", 2, 2, { type: "listItem", id: "lst", index: 0 }],
    ]);

    // Option guards require EVERY element in targets[] to satisfy draw fillMode/order and revealChart order
    for (const badDrawAction of [
      {
        effect: "draw" as const,
        targets: [target.svgElement("art", "ring"), target.node("divider")],
        fillMode: "fade" as const,
      },
      {
        effect: "draw" as const,
        targets: [target.svgElement("art", "ring"), target.node("divider")],
        order: "parallel" as const,
      },
    ]) {
      const badDrawOptRes = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: [badDrawAction] }] })],
        }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(badDrawOptRes.diagnostics.some((d) => d.code === "INCOMPATIBLE_ACTION_TARGET")).toBe(
        true,
      );
    }

    const badChartOrderRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "revealChart",
                    targets: [target.node("stacked"), target.node("bars")],
                    order: "series",
                  },
                ],
              },
            ],
          }),
        ],
      }),
      dagTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(badChartOrderRes.diagnostics.some((d) => d.code === "INCOMPATIBLE_ACTION_TARGET")).toBe(
      true,
    );

    // Multi-chart revealChart.targets[] tracks per-target autoChartMarks & stackedCategoryOwners
    const multiChartRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "revealChart",
                    targets: [target.node("bars"), target.node("stacked")],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      dagTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(multiChartRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    expect(multiChartRes.scenes[0]?.actions[0]?.autoChartMarks).toEqual([
      {
        frameTarget: { type: "chart", id: "bars", target: { kind: "mark", markIndex: 0 } },
        targetKey: frameTargetKey({
          type: "chart",
          id: "bars",
          target: { kind: "mark", markIndex: 0 },
        }),
        ownerNodeId: "bars",
        targetIndex: 0,
      },
      {
        frameTarget: { type: "chart", id: "stacked", target: { kind: "mark", markIndex: 0 } },
        targetKey: frameTargetKey({
          type: "chart",
          id: "stacked",
          target: { kind: "mark", markIndex: 0 },
        }),
        ownerNodeId: "stacked",
        targetIndex: 1,
      },
    ]);

    // Intra-action overlap across distinct targetIndex emits DUPLICATE_ENTRANCE; single-target treemapGroup succeeds
    const intraDupCases: readonly ActionSpec[] = [
      { effect: "reveal", targets: [target.node("card-a"), target.node("card-a")] },
      { effect: "revealRows", targets: [target.node("tbl"), target.tableBodyRow("tbl", 0)] },
      {
        effect: "revealChart",
        targets: [target.treemapGroup("gtm", 0), target.tile("gtm", { group: 0, item: 0 })],
      },
      { effect: "draw", targets: [target.node("art"), target.svgElement("art", "ring")] },
    ];
    for (const act of intraDupCases) {
      const r = resolveStoryboard(
        storyboard({ scenes: [scene({ pageId: "p1", beats: [{ actions: [act] }] })] }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(
        r.diagnostics.some((d) => d.code === "DUPLICATE_ENTRANCE"),
        act.effect,
      ).toBe(true);
    }
    const singleGroupRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "revealChart", targets: [target.treemapGroup("gtm", 0)] }] },
            ],
          }),
        ],
      }),
      dagTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(singleGroupRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // --- Scenario 6: DAG-frontier shared-node anchor skipping & strict rejections ---
    const dagSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["rev", "gp", "ebitda", "fcf"]),
                },
              ],
            },
            {
              actions: [
                {
                  effect: "revealChart",
                  targets: [
                    target.sankeyPath("sk", ["gp", "rd"]),
                    target.sankeyPath("sk", ["gp", "sga"]),
                  ],
                  staggerSec: 0,
                },
              ],
            },
            {
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["alt", "ebitda", "tax"]),
                },
              ],
            },
            {
              // Bridge link between two already-entered nodes (`alt` in beat 2, `gp` in beat 0)
              actions: [
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["alt", "gp"]),
                },
              ],
            },
          ],
        }),
      ],
    });
    const dagRes = resolveStoryboard(dagSb, dagTargets, VIDEO_PRESETS["1080p"]);
    expect(dagRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    const beat0Items = dagRes.scenes[0]?.actions[0]?.entranceItems ?? [];
    expect(beat0Items.map((i) => [i.targetKey, i.sankeyPathHopIndex])).toHaveLength(7);
    expect(beat0Items.map((i) => i.sankeyPathHopIndex)).toEqual([0, 1, 2, 3, 4, 5, 6]);

    // Beat 1 skips `gp` on BOTH branches, assigning hop indices [0, 1] per branch
    const beat1Items = dagRes.scenes[0]?.actions[1]?.entranceItems ?? [];
    expect(beat1Items.map((i) => [i.targetIndex, i.sankeyPathHopIndex, i.frameTarget])).toEqual([
      [
        0,
        0,
        { type: "chart", id: "sk", target: { kind: "sankeyLink", sourceId: "gp", targetId: "rd" } },
      ],
      [0, 1, { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "rd" } }],
      [
        1,
        0,
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "gp", targetId: "sga" },
        },
      ],
      [1, 1, { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "sga" } }],
    ]);

    // Beat 2 skips interior anchor `ebitda` -> [alt (0), alt->ebitda (1), ebitda->tax (2), tax (3)]
    const beat2Items = dagRes.scenes[0]?.actions[2]?.entranceItems ?? [];
    expect(beat2Items.map((i) => [i.sankeyPathHopIndex, i.frameTarget])).toEqual([
      [0, { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "alt" } }],
      [
        1,
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "alt", targetId: "ebitda" },
        },
      ],
      [
        2,
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "ebitda", targetId: "tax" },
        },
      ],
      [3, { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "tax" } }],
    ]);

    // Beat 3 skips both `alt` and `gp` -> single bridge link [alt->gp (0)]
    const beat3Items = dagRes.scenes[0]?.actions[3]?.entranceItems ?? [];
    expect(beat3Items.map((i) => [i.sankeyPathHopIndex, i.frameTarget])).toEqual([
      [
        0,
        {
          type: "chart",
          id: "sk",
          target: { kind: "sankeyLink", sourceId: "alt", targetId: "gp" },
        },
      ],
    ]);

    // Earlier-beat sankeyNode and sankeyStage also permit subsequent-beat sankeyPath anchor skipping
    for (const beat0Action of [
      { effect: "revealChart" as const, target: target.sankeyNode("sk", "gp") },
      { effect: "revealChart" as const, target: target.sankeyStage("sk", 1) },
    ]) {
      const anchorRes = resolveStoryboard(
        storyboard({
          scenes: [
            scene({
              pageId: "p1",
              beats: [
                { actions: [beat0Action] },
                { actions: [{ effect: "reveal", target: target.sankeyPath("sk", ["gp", "rd"]) }] },
              ],
            }),
          ],
        }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(anchorRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
      expect(anchorRes.scenes[0]?.actions[1]?.entranceItems.map((i) => i.frameTarget)).toEqual([
        { type: "chart", id: "sk", target: { kind: "sankeyLink", sourceId: "gp", targetId: "rd" } },
        { type: "chart", id: "sk", target: { kind: "sankeyNode", nodeId: "rd" } },
      ]);
    }

    // DAG-frontier DUPLICATE_ENTRANCE rejections
    const dagDupStoryboards: readonly StoryboardSpec[] = [
      // Re-entering a sankeyLink
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyPath("sk", ["rev", "gp"]) },
                ],
              },
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyPath("sk", ["rev", "gp", "rd"]) },
                ],
              },
            ],
          }),
        ],
      }),
      // Sharing unentered sankeyNode within same beat across targets[]
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  {
                    effect: "revealChart",
                    targets: [
                      target.sankeyPath("sk", ["gp", "rd"]),
                      target.sankeyPath("sk", ["gp", "sga"]),
                    ],
                  },
                ],
              },
            ],
          }),
        ],
      }),
      // Sharing unentered sankeyNode within same beat across two separate actions
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyPath("sk", ["gp", "rd"]) },
                  { effect: "revealChart", target: target.sankeyPath("sk", ["gp", "sga"]) },
                ],
              },
            ],
          }),
        ],
      }),
      // Earlier-beat part-scoped sankeyNode(..., "shape") does NOT skip
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { actions: [{ effect: "reveal", target: target.sankeyNode("sk", "gp", "shape") }] },
              {
                actions: [{ effect: "revealChart", target: target.sankeyPath("sk", ["gp", "rd"]) }],
              },
            ],
          }),
        ],
      }),
      // Direct non-path sankeyNode never skips earlier beat
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyPath("sk", ["rev", "gp"]) },
                ],
              },
              { actions: [{ effect: "revealChart", target: target.sankeyNode("sk", "gp") }] },
            ],
          }),
        ],
      }),
      // Direct non-path sankeyStage never skips earlier beat
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                actions: [
                  { effect: "revealChart", target: target.sankeyPath("sk", ["rev", "gp"]) },
                ],
              },
              { actions: [{ effect: "revealChart", target: target.sankeyStage("sk", 1) }] },
            ],
          }),
        ],
      }),
    ];
    for (const badSb of dagDupStoryboards) {
      const r = resolveStoryboard(badSb, dagTargets, VIDEO_PRESETS["1080p"]);
      expect(r.diagnostics.some((d) => d.code === "DUPLICATE_ENTRANCE")).toBe(true);
    }

    // --- Scenario 7: highlight on sankeyPath & branching targets[] deduplication ---
    const okHighlights: readonly ActionSpec[][] = [
      // Shared prefix paths in single highlight.targets[] -> zero CONFLICTING_ACTION
      [
        {
          effect: "highlight",
          targets: [
            target.sankeyPath("sk", ["rev", "gp", "rd"]),
            target.sankeyPath("sk", ["rev", "gp", "sga"]),
          ],
        },
      ],
      // Path + member node in single highlight.targets[] -> zero CONFLICTING_ACTION
      [
        {
          effect: "highlight",
          targets: [target.sankeyPath("sk", ["rev", "gp", "rd"]), target.sankeyNode("sk", "gp")],
        },
      ],
      // Non-overlapping fractional windows sharing junction node `gp` -> zero CONFLICTING_ACTION
      [
        {
          effect: "highlight",
          target: target.sankeyPath("sk", ["rev", "gp"]),
          at: 0,
          untilAt: 0.5,
        },
        {
          effect: "highlight",
          target: target.sankeyPath("sk", ["gp", "ebitda"]),
          at: 0.5,
          untilAt: 1,
        },
      ],
    ];
    for (const actions of okHighlights) {
      const r = resolveStoryboard(
        storyboard({ scenes: [scene({ pageId: "p1", beats: [{ actions }] })] }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(r.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    }

    const conflictHighlights: readonly ActionSpec[][] = [
      // Duplicate identical sankeyPath (including label-aliased equivalent)
      [
        {
          effect: "highlight",
          targets: [
            target.sankeyPath("sk", ["rev", "gp"]),
            target.sankeyPath("sk", [{ label: "Revenue" }, { label: "Gross Profit" }]),
          ],
        },
      ],
      // Duplicate non-path selector inside targets[]
      [
        {
          effect: "highlight",
          targets: [
            target.sankeyNode("sk", "gp"),
            target.sankeyNode("sk", { label: "Gross Profit" }),
          ],
        },
      ],
      // Overlapping same-beat highlight actions sharing an expanded node (`gp`)
      [
        {
          effect: "highlight",
          target: target.sankeyPath("sk", ["rev", "gp"]),
          at: 0,
          untilAt: 0.6,
        },
        {
          effect: "highlight",
          target: target.sankeyPath("sk", ["gp", "rd"]),
          at: 0.4,
          untilAt: 0.9,
        },
      ],
      // Overlapping same-beat highlight actions sharing an expanded link (`rev->gp`)
      [
        { effect: "highlight", target: target.sankeyPath("sk", ["rev", "gp"]) },
        {
          effect: "highlight",
          target: target.sankeyLink("sk", { sourceId: "rev", targetId: "gp" }),
        },
      ],
    ];
    for (const actions of conflictHighlights) {
      const r = resolveStoryboard(
        storyboard({ scenes: [scene({ pageId: "p1", beats: [{ actions }] })] }),
        dagTargets,
        VIDEO_PRESETS["1080p"],
      );
      expect(r.diagnostics.some((d) => d.code === "CONFLICTING_ACTION")).toBe(true);
    }
  });

  it("supports zoom on chart sub-targets, sankeyPath, and mixed targets[] while rejecting explicit parts, missing/zero-area rects, and non-zoomable selectors (Scenarios 4 & 5)", () => {
    const chartZoomTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "hero-card",
              kind: "box",
              astPath: "pages[0].root.children[0].node",
              rect: { x: 640, y: 40, width: 260, height: 120 },
            },
            {
              id: "sk",
              kind: "chart",
              astPath: "pages[0].root.children[1].node",
              rect: { x: 40, y: 60, width: 520, height: 220 },
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, label: "In", nodeIds: ["rev"] },
                  { stageIndex: 1, label: "Mid", nodeIds: ["gp"] },
                  { stageIndex: 2, label: "Out", nodeIds: ["rd", "sga"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyStage", stageIndex: 0 },
                    label: "In",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 50, y: 70, width: 60, height: 190 },
                  },
                  {
                    target: { kind: "sankeyStage", stageIndex: 1 },
                    label: "Mid",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 250, y: 80, width: 60, height: 170 },
                  },
                  {
                    target: { kind: "sankeyStage", stageIndex: 2 },
                    label: "Out",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 450, y: 80, width: 70, height: 180 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rev" },
                    label: "Revenue",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 55, y: 90, width: 24, height: 150 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "Gross Profit",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 255, y: 100, width: 24, height: 130 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "rd" },
                    label: "R&D",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 460, y: 95, width: 24, height: 70 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "sga" },
                    label: "SG&A",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 460, y: 180, width: 24, height: 60 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 79, y: 95, width: 176, height: 130 },
                  },
                  {
                    // Link with zero primitives (omitted rect) -> sankeyPath still frames endpoints!
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "rd" },
                    hasShape: false,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "sga" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 279, y: 165, width: 181, height: 70 },
                  },
                ],
              },
            },
            {
              id: "sk-empty",
              kind: "chart",
              astPath: "pages[0].root.children[2].node",
              rect: { x: 40, y: 300, width: 200, height: 80 },
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, label: "A", nodeIds: ["a1", "a2"] },
                  { stageIndex: 1, label: "B", nodeIds: ["b1", "b2"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyNode", nodeId: "a1" },
                    label: "A1",
                    hasShape: false,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "b1" },
                    label: "B1",
                    hasShape: false,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "a1", targetId: "b1" },
                    hasShape: false,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "a2" },
                    label: "A2",
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 50, y: 310, width: 0, height: 20 },
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "b2" },
                    label: "B2",
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 120, y: 310, width: 10, height: 0 },
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "a2", targetId: "b2" },
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 50, y: 310, width: 0, height: 0 },
                  },
                ],
              },
            },
            {
              id: "tm",
              kind: "chart",
              astPath: "pages[0].root.children[3].node",
              rect: { x: 260, y: 300, width: 240, height: 180 },
              detail: {
                type: "chart",
                preset: "groupedTreemap",
                categories: [],
                series: ["Software", "Services"],
                marks: [],
                targets: [
                  {
                    target: { kind: "treemapGroup", groupIndex: 0 },
                    label: "Software",
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                    rect: { x: 264, y: 304, width: 150, height: 172 },
                  },
                  {
                    target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                    label: "Core",
                    hasShape: true,
                    hasLabel: true,
                    layoutOrder: 0,
                    rect: { x: 268, y: 320, width: 142, height: 152 },
                  },
                ],
              },
            },
            {
              id: "bars",
              kind: "chart",
              astPath: "pages[0].root.children[4].node",
              rect: { x: 540, y: 300, width: 360, height: 180 },
              detail: {
                type: "chart",
                preset: "timelineBars",
                categories: ["Q1", "Q2", "Q3"],
                series: [],
                marks: [{ markIndex: 0, kind: "referenceLine", label: "Target" }],
                targets: [
                  {
                    target: { kind: "bar", categoryIndex: 0 },
                    label: "Q1",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 580, y: 340, width: 44, height: 110 },
                  },
                  {
                    target: { kind: "bar", categoryIndex: 1 },
                    label: "Q2",
                    hasShape: false,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "bar", categoryIndex: 2 },
                    label: "Q3",
                    hasShape: true,
                    hasLabel: false,
                    rect: { x: 740, y: 380, width: 0, height: 50 },
                  },
                  {
                    target: { kind: "mark", markIndex: 0 },
                    label: "Target",
                    hasShape: true,
                    hasLabel: true,
                    rect: { x: 560, y: 360, width: 320, height: 12 },
                  },
                ],
              },
            },
            {
              id: "diag",
              kind: "diagram",
              astPath: "pages[0].root.children[5].node",
              rect: { x: 640, y: 180, width: 260, height: 100 },
              detail: {
                type: "diagram",
                anchors: [
                  { name: "a", rect: { x: 650, y: 200, width: 60, height: 30 } },
                  { name: "b", rect: { x: 820, y: 200, width: 60, height: 30 } },
                ],
                connectors: [
                  { kind: "edge", index: 0, fromAnchor: "a", toAnchor: "b", labels: [] },
                  {
                    kind: "bus",
                    index: 1,
                    fromAnchor: "a",
                    labels: [],
                    branches: [{ index: 0, toAnchor: "b", labels: [] }],
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    // Scenario 4: Single-target, sankeyPath (including zero-primitive link), multi-sankeyPath, and mixed zoom selections.
    const validActions: readonly ActionSpec[] = [
      { effect: "zoom", target: target.sankeyNode("sk", "rev") },
      { effect: "zoom", target: target.sankeyStage("sk", "Mid") },
      { effect: "zoom", target: target.sankeyLink("sk", { sourceId: "rev", targetId: "gp" }) },
      { effect: "zoom", target: target.sankeyPath("sk", ["gp", "rd"]) },
      { effect: "zoom", target: target.treemapGroup("tm", "Software") },
      { effect: "zoom", target: target.bar("bars", "Q1") },
      { effect: "zoom", target: target.mark("bars", { label: "Target" }) },
      {
        effect: "zoom",
        targets: [target.sankeyPath("sk", ["rev", "gp"]), target.sankeyPath("sk", ["gp", "sga"])],
      },
      { effect: "zoom", targets: [target.sankeyNode("sk", "rev"), target.node("hero-card")] },
    ];
    const okRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: validActions.map((a) => ({ actions: [a] })),
          }),
        ],
      }),
      chartZoomTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(okRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    // Chart nodes referenced solely via zoom must not appear in unreferencedTargets.
    expect(okRes.unreferencedTargets.some((u) => u.nodeId === "sk")).toBe(false);
    expect(okRes.unreferencedTargets.some((u) => u.nodeId === "tm")).toBe(false);
    expect(okRes.unreferencedTargets.some((u) => u.nodeId === "bars")).toBe(false);

    // Check graceful sankeyPath union rect when link rect is omitted (union of gp + rd endpoints).
    const gpRdAction = okRes.scenes[0]?.actions[3];
    expect(gpRdAction?.resolvedTarget?.rect).toEqual({
      x: 255,
      y: 95,
      width: 229,
      height: 135,
    });

    // Scenario 5: Explicit part, chartRole, absent/zero-area chart rect, empty/zero-area sankeyPath, diagramConnector, diagramBusBranch.
    const invalidCases: readonly { readonly action: ActionSpec; readonly pattern: RegExp }[] = [
      {
        action: { effect: "zoom", target: target.bar("bars", 0, "shape") },
        pattern: /without explicit part/i,
      },
      {
        // Even on a target whose ChartTargetEntry.rect is absent, explicit `part` must report part incompatibility first.
        action: { effect: "zoom", target: target.bar("bars", 1, "label") },
        pattern: /without explicit part/i,
      },
      {
        action: { effect: "zoom", target: target.chartRole("bars", "data") },
        pattern: /does not support "chartRole"/i,
      },
      {
        action: { effect: "zoom", target: target.bar("bars", "Q2") },
        pattern: /no bounding rect/i,
      },
      {
        action: { effect: "zoom", target: target.bar("bars", "Q3") },
        pattern: /zero area/i,
      },
      {
        action: { effect: "zoom", target: target.sankeyPath("sk-empty", ["a1", "b1"]) },
        pattern: /no bounding rect/i,
      },
      {
        action: { effect: "zoom", target: target.sankeyPath("sk-empty", ["a2", "b2"]) },
        pattern: /no bounding rect/i,
      },
      {
        action: { effect: "zoom", target: target.diagramConnector("diag", 0) },
        pattern: /does not support "diagramConnector"/i,
      },
      {
        action: { effect: "zoom", target: target.diagramBusBranch("diag", 1, 0) },
        pattern: /does not support "diagramBusBranch"/i,
      },
    ];
    for (const tc of invalidCases) {
      const res = resolveStoryboard(
        storyboard({
          scenes: [scene({ pageId: "p1", beats: [{ actions: [tc.action] }] })],
        }),
        chartZoomTargets,
        VIDEO_PRESETS["1080p"],
      );
      const incompat = res.diagnostics.filter((d) => d.code === "INCOMPATIBLE_ACTION_TARGET");
      expect(incompat, tc.pattern.source).toHaveLength(1);
      expect(incompat[0]?.message, tc.pattern.source).toMatch(tc.pattern);
    }
  });

  it("rejects computed beatKey collisions between implicit and explicit beat IDs in storyboard() and resolveStoryboard()", () => {
    expect(() =>
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { caption: "First", durationSec: 1.0 },
              { id: "scene-0.beat-0", caption: "Second", durationSec: 1.0 },
            ],
          }),
        ],
      }),
    ).toThrow(/duplicate beat key "scene-0\.beat-0"/);

    // Reverse order (explicit first, implicit second) must also be caught.
    expect(() =>
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { id: "scene-0.beat-1", caption: "First", durationSec: 1.0 },
              { caption: "Second", durationSec: 1.0 },
            ],
          }),
        ],
      }),
    ).toThrow(/duplicate beat key "scene-0\.beat-1"/);

    // Raw un-normalized storyboard passed to resolveStoryboard emits INVALID_BEAT_TIMING.
    const rawResolved = resolveStoryboard(
      {
        scenes: [
          {
            pageId: "p1",
            beats: [
              { caption: "First", durationSec: 1.0 },
              { id: "scene-0.beat-0", caption: "Second", durationSec: 1.0 },
            ],
          },
        ],
      },
      {
        pages: [{ page: 1, pageId: "p1", size: { width: 960, height: 540 }, nodes: [], spans: [] }],
      },
      VIDEO_PRESETS["1080p"],
    );
    expect(rawResolved.diagnostics.some((d) => d.code === "INVALID_BEAT_TIMING")).toBe(true);
  });

  it("validates raw morph transitions and emits MORPH_NO_MATCHED_TARGETS across unmatched, repeated-page, EMPTY_SCENE, and skip boundaries (Scenarios 1 & 3)", () => {
    const morphDocTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "empty-a",
          size: { width: 960, height: 540 },
          nodes: [],
          spans: [],
        },
        {
          page: 2,
          pageId: "named-a",
          size: { width: 960, height: 540 },
          nodes: [{ id: "only-a", kind: "box", astPath: "pages[1].root", rect: RECT }],
          spans: [],
        },
        {
          page: 3,
          pageId: "named-b",
          size: { width: 960, height: 540 },
          nodes: [{ id: "only-b", kind: "box", astPath: "pages[2].root", rect: RECT }],
          spans: [],
        },
      ],
    };

    // Raw unbuilt StoryboardSpec with invalid morph keys/durations fails fast in resolveStoryboard
    for (const tc of [
      {
        sb: {
          scenes: [
            {
              pageId: "named-a",
              transition: { type: "morph", direction: "left" },
              beats: [{ durationSec: 1 }],
            },
          ],
        },
        expectedPath: "scenes[0].transition.direction",
      },
      {
        sb: {
          scenes: [
            {
              pageId: "named-a",
              transition: { type: "morph", durationSec: -0.2 },
              beats: [{ durationSec: 1 }],
            },
          ],
        },
        expectedPath: "scenes[0].transition.durationSec",
      },
      {
        sb: {
          defaults: { morphDurationSec: 0.6 },
          scenes: [{ pageId: "named-a", beats: [{ durationSec: 1 }] }],
        },
        expectedPath: "defaults.morphDurationSec",
      },
    ]) {
      let caught: unknown;
      try {
        Reflect.apply(resolveStoryboard, undefined, [
          tc.sb,
          morphDocTargets,
          VIDEO_PRESETS["1080p"],
        ]);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(caught.astPath).toBe(tc.expectedPath);
      }
    }

    // 1. Disjoint named nodes -> MORPH_NO_MATCHED_TARGETS (severity: "warning", sceneIndex: 0, pageId: "named-a")
    //    Fires even when beat durations are omitted and when timing fails!
    const disjointAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "named-a",
            transition: "morph",
            beats: [{ id: "cap-no-dur", caption: "Missing duration", pauseAfter: 0.1 }],
          }),
          scene({
            pageId: "named-b",
            transition: "morph", // final scene -> ignored, must NOT emit MORPH_NO_MATCHED_TARGETS
            beats: [{ id: "b-end", durationSec: 1.0 }],
          }),
        ],
      }),
      targets: morphDocTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    const noMatchDisjoint = disjointAudit.diagnostics.filter(
      (d) => d.code === "MORPH_NO_MATCHED_TARGETS",
    );
    expect(noMatchDisjoint).toHaveLength(1);
    expect(noMatchDisjoint[0]).toMatchObject({
      code: "MORPH_NO_MATCHED_TARGETS",
      severity: "warning",
      sceneIndex: 0,
      pageId: "named-a",
    });
    expect(disjointAudit.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION")).toBe(true);

    // 2. Repeated-page morph on page with ZERO named nodes + EMPTY_SCENE -> emits MORPH_NO_MATCHED_TARGETS
    const repeatedEmpty = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "empty-a", transition: "morph", beats: [] }),
          scene({ pageId: "empty-a", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      morphDocTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(repeatedEmpty.diagnostics.some((d) => d.code === "EMPTY_SCENE")).toBe(true);
    expect(repeatedEmpty.diagnostics.filter((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toEqual([
      expect.objectContaining({
        code: "MORPH_NO_MATCHED_TARGETS",
        severity: "warning",
        sceneIndex: 0,
        pageId: "empty-a",
      }),
    ]);

    // 3. Repeated-page morph on page WITH named nodes -> NO MORPH_NO_MATCHED_TARGETS
    const repeatedNamed = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "named-a", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "named-a", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      morphDocTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(repeatedNamed.diagnostics.filter((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toEqual(
      [],
    );

    // 4. UNKNOWN_PAGE_ID on either endpoint skips MORPH_NO_MATCHED_TARGETS
    const unknownFrom = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "missing-from", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "named-a", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      morphDocTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(unknownFrom.diagnostics.some((d) => d.code === "UNKNOWN_PAGE_ID")).toBe(true);
    expect(unknownFrom.diagnostics.some((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toBe(false);

    const unknownTo = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "named-a", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "missing-to", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      morphDocTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(unknownTo.diagnostics.some((d) => d.code === "UNKNOWN_PAGE_ID")).toBe(true);
    expect(unknownTo.diagnostics.some((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toBe(false);
  });

  it("emits MORPH_TARGET_HIDDEN_ON_ENTRY across all entrance ownership paths, respects AST pre-order & earliest beat, and ignores attention-only or unmatched-child entrances (Scenario 4)", () => {
    // Rich 2-page fixture exercising every FrameTarget ownership path, AST prefix guard,
    // unnamed connector labels (edge + bus branch), unnamed diagramAnchor parentAnchor chain + cycle,
    // composite chart/sankey/table/list/diagram/svg sub-targets, attention-only actions, and unmatched children.
    const makePageNodes = (pageIdx: number): NodeTargetInfo[] => {
      const p = `pages[${pageIdx}].root`;
      return [
        // Direct entrance targets
        { id: "direct-b0", kind: "box", astPath: `${p}.children[0].node`, rect: RECT },
        { id: "direct-b1", kind: "rule", astPath: `${p}.children[1].node`, rect: RECT },

        // Ancestor container + matched child + unmatched child + numeric sibling prefix trap (children[2] vs children[20])
        { id: "outer-container", kind: "box", astPath: `${p}.children[2].node`, rect: RECT },
        {
          id: "child-in-outer",
          kind: "text",
          astPath: `${p}.children[2].node.children[0].node`,
          rect: RECT,
        },
        {
          id: "sibling-20",
          kind: "box",
          astPath: `${p}.children[20].node`,
          rect: RECT,
        },
        // Matched container holding an unmatched child that has an entrance -> MUST NOT warn on matched-parent!
        { id: "matched-parent", kind: "box", astPath: `${p}.children[3].node`, rect: RECT },
        ...(pageIdx === 1
          ? [
              {
                id: "unmatched-child",
                kind: "text" as const,
                astPath: `${p}.children[3].node.child`,
                rect: RECT,
              },
            ]
          : []),

        // Attention-only matched node -> MUST NOT warn!
        { id: "attention-only", kind: "box", astPath: `${p}.children[4].node`, rect: RECT },

        // Diagram with named anchor, unnamed anchor hierarchy (+ cycle guard), named edge label,
        // auto-named edge label, explicit-override named label, unnamed edge label subtree, unnamed bus branch label subtree
        {
          id: "diag-direct",
          kind: "diagram",
          astPath: `${p}.children[5].node`,
          rect: RECT,
          detail: {
            type: "diagram",
            anchors: [
              { name: "named-anc", rect: RECT, elementId: "anchor-alias-box" },
              { name: "unnamed-outer", rect: RECT },
              { name: "unnamed-mid", rect: RECT, parentAnchor: "unnamed-outer" },
              {
                name: "nested-named-anc",
                rect: RECT,
                elementId: "desc-anchor-node",
                parentAnchor: "unnamed-mid",
              },
              // Synthetic cycle between two anchors to verify cycle guard terminates cleanly
              { name: "cyc-a", rect: RECT, parentAnchor: "cyc-b" },
              { name: "cyc-b", rect: RECT, parentAnchor: "cyc-a", elementId: "cyc-node" },
              { name: "dst", rect: RECT },
            ],
            connectors: [
              {
                kind: "edge",
                index: 0,
                fromAnchor: "named-anc",
                toAnchor: "dst",
                labels: [
                  { index: 0, elementId: "lbl-named-explicit", rect: RECT },
                  { index: 1, elementId: "lbl-auto-named", rect: RECT },
                  { index: 2, rect: RECT },
                ],
              },
              {
                kind: "bus",
                index: 1,
                fromAnchor: "named-anc",
                labels: [],
                branches: [
                  {
                    index: 0,
                    toAnchor: "dst",
                    labels: [{ index: 0, rect: RECT }],
                  },
                ],
              },
            ],
          },
        },
        {
          id: "anchor-alias-box",
          kind: "box",
          astPath: `${p}.children[5].node.child.children[0].node`,
          rect: RECT,
        },
        {
          id: "child-in-anchor-alias",
          kind: "text",
          astPath: `${p}.children[5].node.child.children[0].node.child`,
          rect: RECT,
        },
        {
          id: "desc-anchor-node",
          kind: "box",
          astPath: `${p}.children[5].node.child.children[1].node`,
          rect: RECT,
        },
        {
          id: "desc-anchor-grandchild",
          kind: "text",
          astPath: `${p}.children[5].node.child.children[1].node.child`,
          rect: RECT,
        },
        {
          id: "cyc-node",
          kind: "box",
          astPath: `${p}.children[5].node.child.children[2].node`,
          rect: RECT,
        },
        {
          id: "lbl-named-explicit",
          kind: "box",
          astPath: `${p}.children[5].node.connectors[0].labels[0].node`,
          rect: RECT,
        },
        {
          id: "lbl-auto-named",
          kind: "box",
          astPath: `${p}.children[5].node.connectors[0].labels[1].node`,
          rect: RECT,
        },
        {
          id: "inner-of-unnamed-edge-lbl",
          kind: "text",
          astPath: `${p}.children[5].node.connectors[0].labels[2].node.child`,
          rect: RECT,
        },
        {
          id: "inner-of-unnamed-bus-lbl",
          kind: "text",
          astPath: `${p}.children[5].node.connectors[1].branches[0].labels[0].node.child`,
          rect: RECT,
        },

        // Composite nodes: bar chart, sankey chart, table, list, SVG image
        {
          id: "comp-bars",
          kind: "chart",
          astPath: `${p}.children[6].node`,
          rect: RECT,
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
                rect: RECT,
              },
              {
                target: { kind: "bar", categoryIndex: 1 },
                label: "Q2",
                hasShape: true,
                hasLabel: true,
                rect: RECT,
              },
            ],
          },
        },
        {
          id: "comp-sankey",
          kind: "chart",
          astPath: `${p}.children[7].node`,
          rect: RECT,
          detail: {
            type: "chart",
            preset: "sankey",
            categories: [],
            series: [],
            marks: [],
            sankeyStages: [
              { stageIndex: 0, nodeIds: ["a"] },
              { stageIndex: 1, nodeIds: ["b"] },
            ],
            targets: [
              {
                target: { kind: "sankeyNode", nodeId: "a" },
                label: "A",
                hasShape: true,
                hasLabel: true,
                rect: RECT,
              },
              {
                target: { kind: "sankeyNode", nodeId: "b" },
                label: "B",
                hasShape: true,
                hasLabel: true,
                rect: RECT,
              },
              {
                target: { kind: "sankeyLink", sourceId: "a", targetId: "b" },
                hasShape: true,
                hasLabel: false,
                rect: RECT,
              },
            ],
          },
        },
        {
          id: "comp-table",
          kind: "table",
          astPath: `${p}.children[8].node`,
          rect: RECT,
          detail: {
            type: "table",
            headerRows: [
              {
                index: 0,
                firstCellText: "Col",
                rect: RECT,
                cells: [{ colStart: 0, colSpan: 1, rect: RECT }],
              },
            ],
            bodyRows: [
              {
                index: 0,
                kind: "data",
                firstCellText: "Row0",
                rect: RECT,
                cells: [{ colStart: 0, colSpan: 1, rect: RECT }],
              },
            ],
            columns: [{ index: 0, headerText: "Col", rect: RECT }],
          },
        },
        {
          id: "comp-list",
          kind: "list",
          astPath: `${p}.children[9].node`,
          rect: RECT,
          detail: {
            type: "list",
            items: [{ index: 0, depth: 0, text: "Item 0", rect: RECT }],
          },
        },
        {
          id: "comp-svg",
          kind: "image",
          astPath: `${p}.children[10].node`,
          rect: RECT,
          detail: {
            type: "image",
            format: "svg",
            svgElements: [{ id: "ring", kind: "path", rect: RECT }],
          },
        },
      ];
    };

    const twoPageTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "from-p",
          size: { width: 960, height: 540 },
          nodes: makePageNodes(0),
          spans: [],
        },
        {
          page: 2,
          pageId: "to-p",
          size: { width: 960, height: 540 },
          nodes: makePageNodes(1),
          spans: [],
        },
      ],
    };

    // Omit beat durations (caption-only beats) to verify static morph audit fires before timing!
    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "from-p",
            transition: "morph",
            beats: [{ id: "from-b0", caption: "Outgoing" }],
          }),
          scene({
            pageId: "to-p",
            beats: [
              {
                id: "to-b0",
                caption: "Beat 0 entrances",
                actions: [
                  // (a) Direct reveal in beat 0
                  { effect: "reveal", target: target.node("direct-b0") },
                  // (d) Direct container ancestor reveal (hides outer-container + child-in-outer, NOT sibling-20)
                  { effect: "reveal", target: target.node("outer-container") },
                  // Unmatched child inside matched-parent -> must NOT warn on matched-parent
                  { effect: "reveal", target: target.node("unmatched-child") },
                  // Attention-only on attention-only -> must NOT warn
                  { effect: "highlight", target: target.node("attention-only") },
                  { effect: "emphasisBox", target: target.node("attention-only") },
                  { effect: "zoom", target: target.node("attention-only") },
                  // (b) aliasNode from named diagramAnchor -> hides anchor-alias-box + child-in-anchor-alias
                  { effect: "reveal", target: target.diagramAnchor("diag-direct", "named-anc") },
                  // (d) unnamed diagramAnchor -> hides desc-anchor-node + desc-anchor-grandchild + composite diag-direct
                  {
                    effect: "reveal",
                    target: target.diagramAnchor("diag-direct", "unnamed-outer"),
                  },
                  // (c) draw on edge 0 -> autoConnectorLabels hides lbl-auto-named & inner-of-unnamed-edge-lbl
                  //     while lbl-named-explicit is explicitly owned in beat 1 so beat 1 wins for it!
                  { effect: "draw", target: target.diagramConnector("diag-direct", 0) },
                  // (c) explicit reveal on unnamed bus branch label -> hides inner-of-unnamed-bus-lbl
                  {
                    effect: "reveal",
                    target: target.diagramConnectorLabel("diag-direct", {
                      connector: 1,
                      branch: 0,
                      label: 0,
                    }),
                  },
                  // (e) composite sub-target entrances
                  { effect: "revealChart", target: target.node("comp-bars") },
                  { effect: "revealChart", target: target.sankeyPath("comp-sankey", ["a", "b"]) },
                  { effect: "revealRows", target: target.node("comp-table") },
                  { effect: "reveal", target: target.listItem("comp-list", 0) },
                  { effect: "draw", target: target.svgElement("comp-svg", "ring") },
                ],
              },
              {
                id: "to-b1",
                caption: "Beat 1 later entrances",
                actions: [
                  // (a) Direct draw on beat 1
                  { effect: "draw", target: target.node("direct-b1") },
                  // (b) Explicit aliasNode entrance on named connector label in beat 1 (overrides beat 0 autoConnectorLabel)
                  {
                    effect: "reveal",
                    target: target.diagramConnectorLabel("diag-direct", {
                      connector: 0,
                      label: { elementId: "lbl-named-explicit" },
                    }),
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: twoPageTargets,
      video: VIDEO_PRESETS["1080p"],
    });

    const hiddenDiags = report.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY");

    // Must preserve exact `to_page` AST pre-order and emit at most ONE warning per matched node
    expect(hiddenDiags.map((d) => ({ target: d.target, beatIndex: d.beatIndex }))).toEqual([
      { target: "direct-b0", beatIndex: 0 },
      { target: "direct-b1", beatIndex: 1 },
      { target: "outer-container", beatIndex: 0 },
      { target: "child-in-outer", beatIndex: 0 },
      { target: "diag-direct", beatIndex: 0 },
      { target: "anchor-alias-box", beatIndex: 0 },
      { target: "child-in-anchor-alias", beatIndex: 0 },
      { target: "desc-anchor-node", beatIndex: 0 },
      { target: "desc-anchor-grandchild", beatIndex: 0 },
      { target: "lbl-named-explicit", beatIndex: 1 },
      { target: "lbl-auto-named", beatIndex: 0 },
      { target: "inner-of-unnamed-edge-lbl", beatIndex: 0 },
      { target: "inner-of-unnamed-bus-lbl", beatIndex: 0 },
      { target: "comp-bars", beatIndex: 0 },
      { target: "comp-sankey", beatIndex: 0 },
      { target: "comp-table", beatIndex: 0 },
      { target: "comp-list", beatIndex: 0 },
      { target: "comp-svg", beatIndex: 0 },
    ]);

    for (const d of hiddenDiags) {
      expect(d.severity).toBe("warning");
      expect(d.sceneIndex).toBe(1);
      expect(d.pageId).toBe("to-p");
      expect(d.message).toContain('scene 0 (pageId "from-p")');
      expect(d.message).toContain('scene 1 (pageId "to-p")');
    }

    // Verify specific cause wording (direct, ancestor/subtree, composite sub-targets)
    expect(hiddenDiags.find((d) => d.target === "direct-b0")?.message).toContain("direct");
    expect(hiddenDiags.find((d) => d.target === "child-in-outer")?.message).toContain("ancestor");
    expect(hiddenDiags.find((d) => d.target === "inner-of-unnamed-edge-lbl")?.message).toContain(
      "ancestor subtree",
    );
    expect(hiddenDiags.find((d) => d.target === "comp-bars")?.message).toContain(
      "composite sub-targets",
    );

    // Negative assertions: sibling-20 (numeric prefix trap), matched-parent (unmatched child entrance),
    // attention-only (highlight/emphasisBox/zoom), and cyc-node (not under unnamed-outer) MUST NOT warn!
    const warnedTargets = new Set(hiddenDiags.map((d) => d.target));
    expect(warnedTargets.has("sibling-20")).toBe(false);
    expect(warnedTargets.has("matched-parent")).toBe(false);
    expect(warnedTargets.has("attention-only")).toBe(false);
    expect(warnedTargets.has("cyc-node")).toBe(false);

    // Repeated-page morph (`from_page === to_page`) with entrance on destination scene warns too
    const repeatedHidden = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "from-p", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({
            pageId: "from-p",
            beats: [
              {
                durationSec: 1.0,
                actions: [{ effect: "reveal", target: target.node("direct-b0") }],
              },
            ],
          }),
        ],
      }),
      twoPageTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      repeatedHidden.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY"),
    ).toEqual([
      expect.objectContaining({
        code: "MORPH_TARGET_HIDDEN_ON_ENTRY",
        severity: "warning",
        sceneIndex: 1,
        beatIndex: 0,
        pageId: "from-p",
        target: "direct-b0",
      }),
    ]);

    // Earliest-beat tie-breaking when two ancestor containers hide a matched leaf across beats 0 and 1
    const tieTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "t1",
          size: { width: 960, height: 540 },
          nodes: [{ id: "leaf", kind: "text", astPath: "pages[0].root.child", rect: RECT }],
          spans: [],
        },
        {
          page: 2,
          pageId: "t2",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "outer", kind: "box", astPath: "pages[1].root", rect: RECT },
            { id: "inner", kind: "box", astPath: "pages[1].root.child", rect: RECT },
            { id: "leaf", kind: "text", astPath: "pages[1].root.child.child", rect: RECT },
          ],
          spans: [],
        },
      ],
    };
    const tieResolved = resolveStoryboard(
      storyboard({
        scenes: [
          scene({ pageId: "t1", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({
            pageId: "t2",
            beats: [
              {
                durationSec: 1.0,
                actions: [{ effect: "reveal", target: target.node("inner") }],
              },
              {
                durationSec: 1.0,
                actions: [{ effect: "reveal", target: target.node("outer") }],
              },
            ],
          }),
        ],
      }),
      tieTargets,
      VIDEO_PRESETS["1080p"],
    );
    const leafWarn = tieResolved.diagnostics.filter(
      (d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY",
    );
    expect(leafWarn).toHaveLength(1);
    expect(leafWarn[0]).toMatchObject({
      sceneIndex: 1,
      beatIndex: 0,
      target: "leaf",
    });
  });

  it("counts non-final morph-matched NodeSpec.ids as referenced on both pages while keeping unmatched and final-scene nodes unreferenced (Scenario 5)", () => {
    const refTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "m1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "shared-1", kind: "box", astPath: "pages[0].root.children[0].node", rect: RECT },
            { id: "shared-2", kind: "text", astPath: "pages[0].root.children[1].node", rect: RECT },
            { id: "only-m1", kind: "box", astPath: "pages[0].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "m2",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "shared-1", kind: "box", astPath: "pages[1].root.children[0].node", rect: RECT },
            { id: "shared-2", kind: "text", astPath: "pages[1].root.children[1].node", rect: RECT },
            { id: "only-m2", kind: "box", astPath: "pages[1].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
      ],
    };

    // 1. Non-final morph marks `shared-1` and `shared-2` as referenced on BOTH `m1` and `m2`
    //    even with ZERO beat actions; `only-m1` and `only-m2` remain unreferenced!
    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({ pageId: "m1", transition: "morph", beats: [{ durationSec: 1.0 }] }),
          scene({ pageId: "m2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      targets: refTargets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(report.hasErrors).toBe(false);
    expect(report.unreferencedTargets).toEqual([
      { pageId: "m1", nodeId: "only-m1" },
      { pageId: "m2", nodeId: "only-m2" },
    ]);
    expect(
      report.diagnostics
        .filter((d) => d.code === "UNREFERENCED_TARGET")
        .map((d) => `${d.pageId}#${d.target}`),
    ).toEqual(["m1#only-m1", "m2#only-m2"]);

    // 2. Final-scene morph resolves to cut and does NOT suppress UNREFERENCED_TARGET
    const finalMorphReport = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [scene({ pageId: "m1", transition: "morph", beats: [{ durationSec: 1.0 }] })],
      }),
      targets: refTargets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(finalMorphReport.unreferencedTargets).toEqual([
      { pageId: "m1", nodeId: "shared-1" },
      { pageId: "m1", nodeId: "shared-2" },
      { pageId: "m1", nodeId: "only-m1" },
    ]);
    expect(
      finalMorphReport.diagnostics.filter((d) => d.code === "UNREFERENCED_TARGET"),
    ).toHaveLength(3);
  });

  it("validates morph exclude/pairs existence, reference accounting, half-invalid claiming, and hidden-on-entry formatting (Scenario 9)", () => {
    const poTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "shared-a", kind: "box", astPath: "pages[0].root.children[0].node", rect: RECT },
            { id: "shared-b", kind: "box", astPath: "pages[0].root.children[1].node", rect: RECT },
            { id: "only-p1", kind: "box", astPath: "pages[0].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "only-p2", kind: "box", astPath: "pages[1].root.children[0].node", rect: RECT },
            { id: "shared-b", kind: "box", astPath: "pages[1].root.children[1].node", rect: RECT },
            { id: "shared-a", kind: "box", astPath: "pages[1].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 3,
          pageId: "p3",
          size: { width: 960, height: 540 },
          nodes: [{ id: "disjoint-3", kind: "box", astPath: "pages[2].root", rect: RECT }],
          spans: [],
        },
      ],
    };

    // 1. Missing pair.from, missing pair.to, both missing, and missing exclude emit UNKNOWN_TARGET;
    //    half-invalid pair `{ from: "typo", to: "shared-b" }` claims `shared-b` so it never auto-matches,
    //    and suppresses cascading MORPH_NO_MATCHED_TARGETS.
    const halfInvalidRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              exclude: ["shared-a"],
              pairs: [{ from: "typo-from", to: "shared-b" }],
            },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(halfInvalidRes.diagnostics.map((d) => d.code)).toEqual(["UNKNOWN_TARGET"]);
    expect(halfInvalidRes.diagnostics[0]).toMatchObject({
      code: "UNKNOWN_TARGET",
      severity: "error",
      sceneIndex: 0,
      pageId: "p1",
      target: "typo-from",
    });
    expect(halfInvalidRes.diagnostics[0]?.message).toContain("from");
    expect(halfInvalidRes.diagnostics[0]?.message).toContain("p1");

    const bothMissingRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              exclude: ["shared-a", "shared-b"],
              pairs: [{ from: "bad-from", to: "bad-to" }],
            },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(bothMissingRes.diagnostics.map((d) => [d.code, d.target])).toEqual([
      ["UNKNOWN_TARGET", "bad-from"],
      ["UNKNOWN_TARGET", "bad-to"],
    ]);
    expect(bothMissingRes.diagnostics[0]?.message).toContain("p1");
    expect(bothMissingRes.diagnostics[1]?.message).toContain("p2");
    expect(bothMissingRes.diagnostics.some((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toBe(
      false,
    );

    // 2. Only an exclude typo on pages with zero shared matches emits BOTH UNKNOWN_TARGET and MORPH_NO_MATCHED_TARGETS.
    const excludeTypoDisjointRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", exclude: ["no-such-id"] },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p3", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(excludeTypoDisjointRes.diagnostics.map((d) => d.code)).toEqual([
      "UNKNOWN_TARGET",
      "MORPH_NO_MATCHED_TARGETS",
    ]);
    expect(excludeTypoDisjointRes.diagnostics[0]).toMatchObject({
      sceneIndex: 0,
      pageId: "p1",
      target: "no-such-id",
    });

    // 3. Excluding all shared matches emits MORPH_NO_MATCHED_TARGETS while still counting excluded IDs as referenced!
    const allExcludedReport = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", exclude: ["shared-a", "shared-b", "only-p1"] },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      targets: poTargets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(allExcludedReport.hasErrors).toBe(false);
    expect(allExcludedReport.diagnostics.some((d) => d.code === "MORPH_NO_MATCHED_TARGETS")).toBe(
      true,
    );
    // `shared-a`, `shared-b`, and one-sided `only-p1` are counted as referenced; only `only-p2` remains unreferenced.
    expect(allExcludedReport.unreferencedTargets).toEqual([{ pageId: "p2", nodeId: "only-p2" }]);

    // 4. Cross-ID pair `shared-a -> shared-b` marks `shared-a` referenced on p1 ONLY and `shared-b` on p2 ONLY
    //    (preempted `shared-b` on p1 and preempted `shared-a` on p2 are NOT falsely marked referenced!).
    const preemptRefReport = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              pairs: [{ from: "shared-a", to: "shared-b" }],
            },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "p2", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      targets: poTargets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(preemptRefReport.hasErrors).toBe(false);
    expect(preemptRefReport.unreferencedTargets).toEqual([
      { pageId: "p1", nodeId: "shared-b" },
      { pageId: "p1", nodeId: "only-p1" },
      { pageId: "p2", nodeId: "only-p2" },
      { pageId: "p2", nodeId: "shared-a" },
    ]);

    // 5. MORPH_TARGET_HIDDEN_ON_ENTRY:
    //    - Entrance on excluded or preempted shared ID suppresses warning.
    //    - Entrances on cross-ID pair targets emit in deterministic `to_page` AST pre-order (`only-p2` before `shared-b`)
    //      with `target: toNode.id` and `"fromId" -> "toId"` in message.
    const hiddenRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              pairs: [
                { from: "shared-a", to: "shared-b" },
                { from: "only-p1", to: "only-p2" },
              ],
            },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({
            pageId: "p2",
            beats: [
              {
                durationSec: 1.0,
                actions: [
                  // Preempted `shared-a` on p2 must NOT warn!
                  { effect: "reveal", target: target.node("shared-a") },
                  // Cross-ID pair targets (authored in reverse AST order to verify `to_page` AST pre-order)
                  { effect: "reveal", target: target.node("shared-b") },
                  { effect: "reveal", target: target.node("only-p2") },
                ],
              },
            ],
          }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    const hiddenWarns = hiddenRes.diagnostics.filter(
      (d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY",
    );
    expect(hiddenWarns.map((d) => d.target)).toEqual(["only-p2", "shared-b"]);
    expect(hiddenWarns[0]?.message).toContain('"only-p1" -> "only-p2"');
    expect(hiddenWarns[1]?.message).toContain('"shared-a" -> "shared-b"');

    // Excluded shared ID with entrance on destination also suppresses MORPH_TARGET_HIDDEN_ON_ENTRY.
    const excludedEntranceRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: { type: "morph", exclude: ["shared-a"] },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({
            pageId: "p2",
            beats: [
              {
                durationSec: 1.0,
                actions: [{ effect: "reveal", target: target.node("shared-a") }],
              },
            ],
          }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(
      excludedEntranceRes.diagnostics.some((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY"),
    ).toBe(false);

    // 6. Final-scene morph with unknown exclude/pairs and UNKNOWN_PAGE_ID endpoints skip existence checks cleanly.
    const finalSkippedRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              exclude: ["ghost-ex"],
              pairs: [{ from: "ghost-from", to: "ghost-to" }],
            },
            beats: [{ durationSec: 1.0 }],
          }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(finalSkippedRes.diagnostics).toEqual([]);
    expect(finalSkippedRes.unreferencedTargets).toEqual([
      { pageId: "p1", nodeId: "shared-a" },
      { pageId: "p1", nodeId: "shared-b" },
      { pageId: "p1", nodeId: "only-p1" },
    ]);

    const unknownPageRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: {
              type: "morph",
              exclude: ["ghost-ex"],
              pairs: [{ from: "ghost-from", to: "ghost-to" }],
            },
            beats: [{ durationSec: 1.0 }],
          }),
          scene({ pageId: "missing-page", beats: [{ durationSec: 1.0 }] }),
        ],
      }),
      poTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(unknownPageRes.diagnostics.map((d) => d.code)).toEqual(["UNKNOWN_PAGE_ID"]);
  });

  it("mirrors Rust Step 3 diagram-scoped morph pairing (lexical anchors, unique edge/bus/branch labels, one-sided named/unnamed, preemption, sameNode, AST order, and page-size guard)", () => {
    const step3Targets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "d1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "diag",
              kind: "diagram",
              astPath: "pages[0].root.children[0].node",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "same-id", rect: RECT, elementId: "shared-anc" },
                  { name: "hub", rect: RECT, elementId: "hub-p1" },
                  { name: "one-side-to", rect: RECT },
                  { name: "one-side-from", rect: RECT, elementId: "named-from-only" },
                  { name: "swap-a", rect: RECT, elementId: "swap-a" },
                  { name: "swap-b", rect: RECT, elementId: "swap-b" },
                  { name: "stolen", rect: RECT, elementId: "stolen-id" },
                  { name: "ex-from", rect: RECT, elementId: "ex-from-anc" },
                  { name: "ex-to", rect: RECT, elementId: "ex-to-anc-from" },
                  { name: "ex-one-side", rect: RECT },
                  { name: "a->b", rect: RECT },
                  { name: "c", rect: RECT },
                  { name: "a", rect: RECT },
                  { name: "b->c", rect: RECT },
                  { name: "br-uniq", rect: RECT },
                  { name: "br-dup", rect: RECT },
                ],
                connectors: [
                  // Unique edge with 2 labels (tests positional zipping: 2 vs 3, plus named-from -> unnamed-to)
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "a->b",
                    toAnchor: "c",
                    labels: [
                      { index: 0, elementId: "e-lbl-p1", rect: RECT },
                      { index: 1, elementId: "e-lbl-from-only", rect: RECT },
                    ],
                  },
                  // Collision-trap distinct edge ("a" -> "b->c") with unnamed-from -> named-to label
                  {
                    kind: "edge",
                    index: 1,
                    fromAnchor: "a",
                    toAnchor: "b->c",
                    labels: [{ index: 0, rect: RECT }],
                  },
                  // Reversed edge ("c" -> "a->b") that must NOT match ("a->b" -> "c")
                  {
                    kind: "edge",
                    index: 2,
                    fromAnchor: "c",
                    toAnchor: "a->b",
                    labels: [{ index: 0, elementId: "rev-p1", rect: RECT }],
                  },
                  // Duplicate edges ("hub" -> "c") -> must be skipped
                  {
                    kind: "edge",
                    index: 3,
                    fromAnchor: "hub",
                    toAnchor: "c",
                    labels: [{ index: 0, elementId: "dup-e1-p1", rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 4,
                    fromAnchor: "hub",
                    toAnchor: "c",
                    labels: [{ index: 0, elementId: "dup-e2-p1", rect: RECT }],
                  },
                  // Unique bus sharing fromAnchor "a->b" with edge 0 (disjoint namespace!),
                  // with 1 unique branch + 2 duplicate branches
                  {
                    kind: "bus",
                    index: 5,
                    fromAnchor: "a->b",
                    labels: [{ index: 0, elementId: "bus-trunk-p1", rect: RECT }],
                    branches: [
                      {
                        index: 0,
                        toAnchor: "br-uniq",
                        labels: [{ index: 0, elementId: "br-uniq-p1", rect: RECT }],
                      },
                      {
                        index: 1,
                        toAnchor: "br-dup",
                        labels: [{ index: 0, elementId: "br-dup1-p1", rect: RECT }],
                      },
                      {
                        index: 2,
                        toAnchor: "br-dup",
                        labels: [{ index: 0, elementId: "br-dup2-p1", rect: RECT }],
                      },
                    ],
                  },
                  // Duplicate buses on fromAnchor "hub" -> skipped completely
                  {
                    kind: "bus",
                    index: 6,
                    fromAnchor: "hub",
                    labels: [{ index: 0, elementId: "dup-bus1-p1", rect: RECT }],
                    branches: [
                      {
                        index: 0,
                        toAnchor: "br-uniq",
                        labels: [{ index: 0, elementId: "dup-bus1-br-p1", rect: RECT }],
                      },
                    ],
                  },
                  {
                    kind: "bus",
                    index: 7,
                    fromAnchor: "hub",
                    labels: [{ index: 0, elementId: "dup-bus2-p1", rect: RECT }],
                    branches: [],
                  },
                ],
              },
            },
            { id: "shared-anc", kind: "box", astPath: "pages[0].root.c1", rect: RECT },
            { id: "hub-p1", kind: "box", astPath: "pages[0].root.c2", rect: RECT },
            { id: "named-from-only", kind: "box", astPath: "pages[0].root.c3", rect: RECT },
            { id: "swap-a", kind: "box", astPath: "pages[0].root.c4", rect: RECT },
            { id: "swap-b", kind: "box", astPath: "pages[0].root.c5", rect: RECT },
            { id: "stolen-id", kind: "box", astPath: "pages[0].root.c6", rect: RECT },
            { id: "ex-from-anc", kind: "box", astPath: "pages[0].root.c7", rect: RECT },
            { id: "ex-to-anc-from", kind: "box", astPath: "pages[0].root.c8", rect: RECT },
            { id: "e-lbl-p1", kind: "text", astPath: "pages[0].root.c9", rect: RECT },
            { id: "e-lbl-from-only", kind: "text", astPath: "pages[0].root.c10", rect: RECT },
            { id: "rev-p1", kind: "text", astPath: "pages[0].root.c11", rect: RECT },
            { id: "dup-e1-p1", kind: "text", astPath: "pages[0].root.c12", rect: RECT },
            { id: "dup-e2-p1", kind: "text", astPath: "pages[0].root.c13", rect: RECT },
            { id: "bus-trunk-p1", kind: "text", astPath: "pages[0].root.c14", rect: RECT },
            { id: "br-uniq-p1", kind: "text", astPath: "pages[0].root.c15", rect: RECT },
            { id: "br-dup1-p1", kind: "text", astPath: "pages[0].root.c16", rect: RECT },
            { id: "br-dup2-p1", kind: "text", astPath: "pages[0].root.c17", rect: RECT },
            { id: "dup-bus1-p1", kind: "text", astPath: "pages[0].root.c18", rect: RECT },
            { id: "dup-bus1-br-p1", kind: "text", astPath: "pages[0].root.c19", rect: RECT },
            { id: "dup-bus2-p1", kind: "text", astPath: "pages[0].root.c20", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "d2",
          size: { width: 960, height: 540 },
          nodes: [
            // Outside node that steals `stolen-id` in Step 2 before Step 3 runs!
            { id: "stolen-id", kind: "box", astPath: "pages[1].root.c0", rect: RECT },
            {
              id: "diag",
              kind: "diagram",
              astPath: "pages[1].root.c1",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "same-id", rect: RECT, elementId: "shared-anc" },
                  { name: "hub", rect: RECT, elementId: "hub-p2" },
                  { name: "one-side-to", rect: RECT, elementId: "named-to-only" },
                  { name: "one-side-from", rect: RECT },
                  { name: "swap-a", rect: RECT, elementId: "swap-a" },
                  { name: "swap-b", rect: RECT, elementId: "swap-b" },
                  { name: "stolen", rect: RECT, elementId: "victim-id" },
                  { name: "ex-from", rect: RECT, elementId: "ex-from-anc-to" },
                  { name: "ex-to", rect: RECT, elementId: "ex-to-anc" },
                  { name: "ex-one-side", rect: RECT, elementId: "ex-one-side-to" },
                  { name: "a->b", rect: RECT },
                  { name: "c", rect: RECT },
                  { name: "a", rect: RECT },
                  { name: "b->c", rect: RECT },
                  { name: "br-uniq", rect: RECT },
                  { name: "br-dup", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "a->b",
                    toAnchor: "c",
                    labels: [
                      { index: 0, elementId: "e-lbl-p2", rect: RECT },
                      { index: 1, rect: RECT },
                      { index: 2, elementId: "e-lbl-extra-p2", rect: RECT },
                    ],
                  },
                  {
                    kind: "edge",
                    index: 1,
                    fromAnchor: "a",
                    toAnchor: "b->c",
                    labels: [{ index: 0, elementId: "e-lbl-to-only", rect: RECT }],
                  },
                  // Duplicate edges ("hub" -> "c")
                  {
                    kind: "edge",
                    index: 2,
                    fromAnchor: "hub",
                    toAnchor: "c",
                    labels: [{ index: 0, elementId: "dup-e1-p2", rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 3,
                    fromAnchor: "hub",
                    toAnchor: "c",
                    labels: [{ index: 0, elementId: "dup-e2-p2", rect: RECT }],
                  },
                  // Unique bus on "a->b"
                  {
                    kind: "bus",
                    index: 4,
                    fromAnchor: "a->b",
                    labels: [{ index: 0, elementId: "bus-trunk-p2", rect: RECT }],
                    branches: [
                      {
                        index: 0,
                        toAnchor: "br-uniq",
                        labels: [{ index: 0, elementId: "br-uniq-p2", rect: RECT }],
                      },
                      {
                        index: 1,
                        toAnchor: "br-dup",
                        labels: [{ index: 0, elementId: "br-dup1-p2", rect: RECT }],
                      },
                      {
                        index: 2,
                        toAnchor: "br-dup",
                        labels: [{ index: 0, elementId: "br-dup2-p2", rect: RECT }],
                      },
                    ],
                  },
                  // Duplicate buses on "hub"
                  {
                    kind: "bus",
                    index: 5,
                    fromAnchor: "hub",
                    labels: [{ index: 0, elementId: "dup-bus1-p2", rect: RECT }],
                    branches: [
                      {
                        index: 0,
                        toAnchor: "br-uniq",
                        labels: [{ index: 0, elementId: "dup-bus1-br-p2", rect: RECT }],
                      },
                    ],
                  },
                  {
                    kind: "bus",
                    index: 6,
                    fromAnchor: "hub",
                    labels: [{ index: 0, elementId: "dup-bus2-p2", rect: RECT }],
                    branches: [],
                  },
                ],
              },
            },
            // Intentionally interleave Step 3 and Step 1/2 nodes in `to_page` AST order to verify sorting!
            { id: "br-uniq-p2", kind: "text", astPath: "pages[1].root.c2", rect: RECT },
            { id: "shared-anc", kind: "box", astPath: "pages[1].root.c3", rect: RECT },
            { id: "hub-p2", kind: "box", astPath: "pages[1].root.c4", rect: RECT },
            { id: "named-to-only", kind: "box", astPath: "pages[1].root.c5", rect: RECT },
            { id: "swap-a", kind: "box", astPath: "pages[1].root.c6", rect: RECT },
            { id: "swap-b", kind: "box", astPath: "pages[1].root.c7", rect: RECT },
            { id: "victim-id", kind: "box", astPath: "pages[1].root.c8", rect: RECT },
            { id: "ex-from-anc-to", kind: "box", astPath: "pages[1].root.c9", rect: RECT },
            { id: "ex-to-anc", kind: "box", astPath: "pages[1].root.c10", rect: RECT },
            { id: "ex-one-side-to", kind: "box", astPath: "pages[1].root.c11", rect: RECT },
            { id: "e-lbl-p2", kind: "text", astPath: "pages[1].root.c12", rect: RECT },
            { id: "e-lbl-extra-p2", kind: "text", astPath: "pages[1].root.c13", rect: RECT },
            { id: "e-lbl-to-only", kind: "text", astPath: "pages[1].root.c14", rect: RECT },
            { id: "dup-e1-p2", kind: "text", astPath: "pages[1].root.c15", rect: RECT },
            { id: "dup-e2-p2", kind: "text", astPath: "pages[1].root.c16", rect: RECT },
            { id: "bus-trunk-p2", kind: "text", astPath: "pages[1].root.c17", rect: RECT },
            { id: "br-dup1-p2", kind: "text", astPath: "pages[1].root.c18", rect: RECT },
            { id: "br-dup2-p2", kind: "text", astPath: "pages[1].root.c19", rect: RECT },
            { id: "dup-bus1-p2", kind: "text", astPath: "pages[1].root.c20", rect: RECT },
            { id: "dup-bus1-br-p2", kind: "text", astPath: "pages[1].root.c21", rect: RECT },
            { id: "dup-bus2-p2", kind: "text", astPath: "pages[1].root.c22", rect: RECT },
          ],
          spans: [],
        },
        // Page 3: different size -> Step 3 MUST be skipped entirely!
        {
          page: 3,
          pageId: "d-diff-size",
          size: { width: 800, height: 600 },
          nodes: [
            {
              id: "diag",
              kind: "diagram",
              astPath: "pages[2].root.c0",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "hub", rect: RECT, elementId: "hub-diff" },
                  { name: "a->b", rect: RECT },
                  { name: "c", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "a->b",
                    toAnchor: "c",
                    labels: [{ index: 0, elementId: "e-lbl-diff", rect: RECT }],
                  },
                ],
              },
            },
            { id: "hub-diff", kind: "box", astPath: "pages[2].root.c1", rect: RECT },
            { id: "e-lbl-diff", kind: "text", astPath: "pages[2].root.c2", rect: RECT },
          ],
          spans: [],
        },
        // Pages 4 & 5: distinct diagram IDs paired explicitly via Step 1 `pairs` across two pages
        {
          page: 4,
          pageId: "d-cross-1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "diag-1",
              kind: "diagram",
              astPath: "pages[3].root.c0",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "core", rect: RECT, elementId: "core-1" },
                  { name: "out", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "core",
                    toAnchor: "out",
                    labels: [{ index: 0, elementId: "cross-lbl-1", rect: RECT }],
                  },
                ],
              },
            },
            { id: "core-1", kind: "box", astPath: "pages[3].root.c1", rect: RECT },
            { id: "cross-lbl-1", kind: "text", astPath: "pages[3].root.c2", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 5,
          pageId: "d-cross-2",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "diag-2",
              kind: "diagram",
              astPath: "pages[4].root.c0",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "core", rect: RECT, elementId: "core-2" },
                  { name: "out", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "core",
                    toAnchor: "out",
                    labels: [{ index: 0, elementId: "cross-lbl-2", rect: RECT }],
                  },
                ],
              },
            },
            { id: "core-2", kind: "box", astPath: "pages[4].root.c1", rect: RECT },
            { id: "cross-lbl-2", kind: "text", astPath: "pages[4].root.c2", rect: RECT },
          ],
          spans: [],
        },
      ],
    };

    // 1. Main d1 -> d2 Step 3 parity test
    const d2RevealTargets = [
      "br-uniq-p2",
      "shared-anc",
      "hub-p2",
      "named-to-only",
      "swap-a",
      "swap-b",
      "victim-id",
      "ex-from-anc-to",
      "ex-to-anc",
      "ex-one-side-to",
      "e-lbl-p2",
      "e-lbl-extra-p2",
      "e-lbl-to-only",
      "dup-e1-p2",
      "dup-e2-p2",
      "bus-trunk-p2",
      "br-dup1-p2",
      "br-dup2-p2",
      "dup-bus1-p2",
      "dup-bus1-br-p2",
      "dup-bus2-p2",
    ];
    const res12 = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "d1",
            transition: {
              type: "morph",
              exclude: ["ex-from-anc", "ex-to-anc", "ex-one-side-to"],
              pairs: [{ from: "swap-a", to: "swap-b" }],
            },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "d2",
            beats: [
              {
                durationSec: 1.0,
                actions: d2RevealTargets.map((id) => ({
                  effect: "reveal" as const,
                  target: target.node(id),
                })),
              },
            ],
          }),
        ],
      }),
      targets: step3Targets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });

    expect(res12.hasErrors).toBe(false);

    // Exact MORPH_TARGET_HIDDEN_ON_ENTRY order MUST match `d2` AST pre-order, with no duplicates
    // and exact pairLabel formatting!
    const hidden12 = res12.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY");
    expect(hidden12.map((d) => d.target)).toEqual([
      "br-uniq-p2",
      "shared-anc",
      "hub-p2",
      "named-to-only",
      "swap-b",
      "e-lbl-p2",
      "e-lbl-to-only",
      "bus-trunk-p2",
    ]);
    expect(hidden12.find((d) => d.target === "br-uniq-p2")?.message).toContain(
      '"br-uniq-p1" -> "br-uniq-p2"',
    );
    expect(hidden12.find((d) => d.target === "shared-anc")?.message).toContain(
      'morph target "shared-anc" from',
    );
    expect(hidden12.find((d) => d.target === "hub-p2")?.message).toContain('"hub-p1" -> "hub-p2"');
    expect(hidden12.find((d) => d.target === "named-to-only")?.message).toContain(
      'morph target "named-to-only" from',
    );
    expect(hidden12.find((d) => d.target === "swap-b")?.message).toContain('"swap-a" -> "swap-b"');
    expect(hidden12.find((d) => d.target === "e-lbl-p2")?.message).toContain(
      '"e-lbl-p1" -> "e-lbl-p2"',
    );
    expect(hidden12.find((d) => d.target === "e-lbl-to-only")?.message).toContain(
      'morph target "e-lbl-to-only" from',
    );
    expect(hidden12.find((d) => d.target === "bus-trunk-p2")?.message).toContain(
      '"bus-trunk-p1" -> "bus-trunk-p2"',
    );

    // Reference accounting on d1: matched Step 3 endpoints (including one-sided named-from -> unnamed-to
    // `named-from-only` and `e-lbl-from-only`) MUST be marked referenced; unmatched / excluded-partner /
    // duplicate-connector nodes MUST remain unreferenced!
    const d1Unref = new Set(
      res12.unreferencedTargets.filter((u) => u.pageId === "d1").map((u) => u.nodeId),
    );
    for (const refId of [
      "diag",
      "shared-anc",
      "hub-p1",
      "named-from-only",
      "swap-a",
      "stolen-id",
      "ex-from-anc",
      "e-lbl-p1",
      "e-lbl-from-only",
      "bus-trunk-p1",
      "br-uniq-p1",
    ]) {
      expect(d1Unref.has(refId), `expected ${refId} on d1 to be referenced`).toBe(false);
    }
    for (const unrefId of [
      "swap-b",
      "ex-to-anc-from",
      "rev-p1",
      "dup-e1-p1",
      "dup-e2-p1",
      "br-dup1-p1",
      "br-dup2-p1",
      "dup-bus1-p1",
      "dup-bus1-br-p1",
      "dup-bus2-p1",
    ]) {
      expect(d1Unref.has(unrefId), `expected ${unrefId} on d1 to remain unreferenced`).toBe(true);
    }

    // 2. Different page sizes (d1 960x540 -> d-diff-size 800x600): Step 3 MUST be skipped completely!
    const diffSizeAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "d1",
            transition: "morph",
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "d-diff-size",
            beats: [
              {
                durationSec: 1.0,
                actions: [
                  { effect: "reveal", target: target.node("hub-diff") },
                  { effect: "reveal", target: target.node("e-lbl-diff") },
                ],
              },
            ],
          }),
        ],
      }),
      targets: step3Targets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(diffSizeAudit.hasErrors).toBe(false);
    expect(
      diffSizeAudit.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY"),
    ).toEqual([]);
    // `hub-p1` and `e-lbl-p1` remain unreferenced on d1 because Step 3 did not run
    expect(
      diffSizeAudit.unreferencedTargets.some((u) => u.pageId === "d1" && u.nodeId === "hub-p1"),
    ).toBe(true);
    expect(
      diffSizeAudit.unreferencedTargets.some((u) => u.pageId === "d1" && u.nodeId === "e-lbl-p1"),
    ).toBe(true);

    // 3. Explicit cross-ID diagram pair across two same-size pages (`diag-1 -> diag-2`):
    //    Step 1 paired diagrams also trigger Step 3 lexical anchor & connector-label pairing!
    const crossDiagAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "d-cross-1",
            transition: { type: "morph", pairs: [{ from: "diag-1", to: "diag-2" }] },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "d-cross-2",
            beats: [
              {
                durationSec: 1.0,
                actions: [
                  { effect: "reveal", target: target.node("core-2") },
                  { effect: "reveal", target: target.node("cross-lbl-2") },
                ],
              },
            ],
          }),
        ],
      }),
      targets: step3Targets,
      video: VIDEO_PRESETS["1080p"],
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(crossDiagAudit.hasErrors).toBe(false);
    expect(crossDiagAudit.unreferencedTargets).toEqual([]);
    const crossHidden = crossDiagAudit.diagnostics.filter(
      (d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY",
    );
    expect(crossHidden.map((d) => d.target)).toEqual(["core-2", "cross-lbl-2"]);
    expect(crossHidden[0]?.message).toContain('"core-1" -> "core-2"');
    expect(crossHidden[1]?.message).toContain('"cross-lbl-1" -> "cross-lbl-2"');

    // 4. Same-page distinct diagrams paired via `pairs` (`sameNode === false` skips duplicate edges
    //    while pairing unique edge) and same-page self-morph (`sameNode === true`)!
    const samePageUniqueVsDupTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "sp",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "diag-a",
              kind: "diagram",
              astPath: "pages[0].root.c0",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "x", rect: RECT },
                  { name: "y", rect: RECT },
                  { name: "z", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "x",
                    toAnchor: "y",
                    labels: [{ index: 0, rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 1,
                    fromAnchor: "x",
                    toAnchor: "y",
                    labels: [{ index: 0, rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 2,
                    fromAnchor: "x",
                    toAnchor: "z",
                    labels: [{ index: 0, rect: RECT }],
                  },
                ],
              },
            },
            {
              id: "diag-b",
              kind: "diagram",
              astPath: "pages[0].root.c1",
              rect: RECT,
              detail: {
                type: "diagram",
                anchors: [
                  { name: "x", rect: RECT },
                  { name: "y", rect: RECT },
                  { name: "z", rect: RECT },
                ],
                connectors: [
                  {
                    kind: "edge",
                    index: 0,
                    fromAnchor: "x",
                    toAnchor: "y",
                    labels: [{ index: 0, elementId: "b-dup-1", rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 1,
                    fromAnchor: "x",
                    toAnchor: "y",
                    labels: [{ index: 0, elementId: "b-dup-2", rect: RECT }],
                  },
                  {
                    kind: "edge",
                    index: 2,
                    fromAnchor: "x",
                    toAnchor: "z",
                    labels: [{ index: 0, elementId: "b-uniq", rect: RECT }],
                  },
                ],
              },
            },
            { id: "b-dup-1", kind: "text", astPath: "pages[0].root.c2", rect: RECT },
            { id: "b-dup-2", kind: "text", astPath: "pages[0].root.c3", rect: RECT },
            { id: "b-uniq", kind: "text", astPath: "pages[0].root.c4", rect: RECT },
            { id: "dummy-from-1", kind: "box", astPath: "pages[0].root.c5", rect: RECT },
            { id: "dummy-from-2", kind: "box", astPath: "pages[0].root.c6", rect: RECT },
            { id: "dummy-from-3", kind: "box", astPath: "pages[0].root.c7", rect: RECT },
          ],
          spans: [],
        },
      ],
    };
    // Preempt Step 2 self-matches of `b-dup-1`, `b-dup-2`, `b-uniq` on `from` side only by pairing them
    // away from `from` -> `dummy-from-*`, so on `to` side `b-dup-1`, `b-dup-2`, `b-uniq` are free for Step 3!
    const samePageCrossRes = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "sp",
            transition: {
              type: "morph",
              pairs: [
                { from: "diag-a", to: "diag-b" },
                { from: "b-dup-1", to: "dummy-from-1" },
                { from: "b-dup-2", to: "dummy-from-2" },
                { from: "b-uniq", to: "dummy-from-3" },
              ],
            },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "sp",
            beats: [
              {
                durationSec: 1.0,
                actions: [
                  { effect: "reveal", target: target.node("b-dup-1") },
                  { effect: "reveal", target: target.node("b-dup-2") },
                  { effect: "reveal", target: target.node("b-uniq") },
                ],
              },
            ],
          }),
        ],
      }),
      targets: samePageUniqueVsDupTargets,
      video: VIDEO_PRESETS["1080p"],
    });
    // Because `sameNode === false` for `diag-a -> diag-b`, duplicate edges `(x -> y)` MUST NOT pair
    // `b-dup-1` or `b-dup-2`, while unique edge `(x -> z)` DOES pair `b-uniq`!
    expect(
      samePageCrossRes.diagnostics
        .filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY")
        .map((d) => d.target),
    ).toEqual(["b-uniq"]);
  });

  it("resolves multiline \\n selectors against real compiled Rust targets() and defers blank-multiline strings to UNKNOWN_TARGET", () => {
    initNode();
    const chartTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        accent: "#0F766E",
        accent2: "#2563EB",
        neg: "#DC2626",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 9, weight: 400, leading: 12, color: "ink" },
      },
      chart: {
        fontRole: "sans",
        series: ["accent", "accent2", "neg"],
        actualColor: "accent",
        forecastColor: "accent2",
        positiveColor: "accent",
        negativeColor: "neg",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "bg",
        legendCardFill: "bg",
        legendCardBorder: "border",
        calloutFill: "bg",
        referenceLineColor: "muted",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 160, shortHeight: 100 },
        minPlotSize: { width: 60, height: 40 },
        typography: {
          regular: { tickSize: 7.5, axisLabelSize: 8, valueSize: 7.5, legendSize: 7.5 },
          compact: { tickSize: 6.5, axisLabelSize: 7, valueSize: 6.5, legendSize: 6.5 },
        },
      },
    });

    const spec = document({
      defaultPageSize: { width: 960, height: 540 },
      themes: { light: chartTheme },
      defaultTheme: "light",
      pages: [
        docPage(
          { id: "ml-1", fill: "bg" },
          box(
            { padding: 12 },
            grid({ columns: [fr(1), fr(1), fr(1)], rows: [fr(1), fr(1)], gap: 10 }, [
              gridItem(
                { col: 0, row: 0 },
                chart(
                  timelineBars({
                    categories: ["Q1\n2026", "Q2\n2026"],
                    values: [100, 140],
                    marks: [callout({ categoryIndex: 1, value: 140, text: "Peak\nQuarter" })],
                  }),
                  { id: "c-bar" },
                ),
              ),
              gridItem(
                { col: 1, row: 0 },
                chart(
                  groupedBars({
                    categories: ["FY\n25", "FY\n26"],
                    series: [barSeries("Core", [50, 70]), barSeries("Edge", [30, 40])],
                  }),
                  { id: "c-grp" },
                ),
              ),
              gridItem(
                { col: 2, row: 0 },
                chart(
                  stackedTimelineBars({
                    categories: ["H1\n26", "H2\n26"],
                    series: [barSeries("Base", [40, 50]), barSeries("Growth", [20, 35])],
                  }),
                  { id: "c-stk" },
                ),
              ),
              gridItem(
                { col: 0, row: 1 },
                chart(
                  pie({
                    slices: [pieSlice("Cloud\nCore", 60), pieSlice("Edge\nAI", 40)],
                  }),
                  { id: "c-pie" },
                ),
              ),
              gridItem(
                { col: 1, row: 1 },
                chart(
                  donut({
                    slices: [pieSlice("SaaS\nARR", 70), pieSlice("Services\nRev", 30)],
                  }),
                  { id: "c-donut" },
                ),
              ),
              gridItem(
                { col: 2, row: 1 },
                chart(
                  varianceBridge({
                    steps: [
                      bridgeTotal("FY25\nBase", 100),
                      bridgeDelta("Vol\nMix", 25),
                      bridgeTotal("FY26\nEnd", 125),
                    ],
                  }),
                  { id: "c-bridge" },
                ),
              ),
            ]),
          ),
        ),
        docPage(
          { id: "ml-2", fill: "bg" },
          box(
            { padding: 12 },
            grid({ columns: [fr(1), fr(1)], rows: [fr(1), fr(1)], gap: 10 }, [
              gridItem(
                { col: 0, row: 0 },
                chart(
                  footballField({
                    ranges: [
                      footballFieldRange("DCF\nRange", 40, 65),
                      footballFieldRange("Comps\nRange", 45, 70),
                    ],
                  }),
                  { id: "c-ff" },
                ),
              ),
              gridItem(
                { col: 1, row: 0 },
                chart(
                  scatter({
                    series: [
                      scatterSeries("Peers", [
                        { x: 10, y: 20, label: "Alpha\nCorp" },
                        { x: 30, y: 45, label: "Beta\nInc" },
                      ]),
                    ],
                  }),
                  { id: "c-xy" },
                ),
              ),
              gridItem(
                { col: 0, row: 1 },
                chart(
                  treemap({
                    items: [treemapItem("North\nAmerica", 65), treemapItem("EMEA\nCore", 35)],
                  }),
                  { id: "c-tm" },
                ),
              ),
              gridItem(
                { col: 1, row: 1 },
                chart(
                  sankey({
                    stages: [
                      sankeyStage([sankeyNode("rev", "Total\nRevenue")], {
                        label: "Stage 1\nTop",
                      }),
                      sankeyStage([sankeyNode("gp", "Gross\nProfit")], {
                        label: "Stage 2\nMargin",
                      }),
                    ],
                    links: [sankeyLink("rev", "gp", 100)],
                  }),
                  { id: "c-sk" },
                ),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiled = compile(spec);
    expect(compiled.hasErrors()).toBe(false);
    const compiledTargets = compiled.targets();

    const okRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "ml-1",
            beats: [
              {
                durationSec: 1,
                actions: [
                  { effect: "highlight", target: target.bar("c-bar", "Q1\n2026") },
                  { effect: "highlight", target: target.mark("c-bar", { label: "Peak\nQuarter" }) },
                  {
                    effect: "highlight",
                    target: target.groupedBar("c-grp", { category: "FY\n25", series: "Core" }),
                  },
                  {
                    effect: "highlight",
                    target: target.stackedSegment("c-stk", {
                      category: "H1\n26",
                      series: "Growth",
                    }),
                  },
                  { effect: "highlight", target: target.stackCategory("c-stk", "H2\n26") },
                  { effect: "highlight", target: target.slice("c-pie", "Cloud\nCore") },
                  { effect: "highlight", target: target.slice("c-donut", "SaaS\nARR") },
                  { effect: "highlight", target: target.bridgeStep("c-bridge", "Vol\nMix") },
                ],
              },
            ],
          }),
          scene({
            pageId: "ml-2",
            beats: [
              {
                durationSec: 1,
                actions: [
                  { effect: "highlight", target: target.range("c-ff", "DCF\nRange") },
                  {
                    effect: "highlight",
                    target: target.xyPoint("c-xy", { series: "Peers", point: "Alpha\nCorp" }),
                  },
                  { effect: "highlight", target: target.tile("c-tm", "North\nAmerica") },
                  { effect: "highlight", target: target.sankeyStage("c-sk", "Stage 1\nTop") },
                  {
                    effect: "highlight",
                    target: target.sankeyNode("c-sk", { label: "Gross\nProfit" }),
                  },
                ],
              },
              {
                durationSec: 1,
                actions: [
                  {
                    effect: "highlight",
                    target: target.sankeyPath("c-sk", [
                      { label: "Total\nRevenue" },
                      { label: "Gross\nProfit" },
                    ]),
                  },
                ],
              },
            ],
          }),
        ],
      }),
      compiledTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(okRes.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    // Blank-multiline strings pass builder validation and resolve cleanly to UNKNOWN_TARGET
    const blankRes = resolveStoryboard(
      storyboard({
        scenes: [
          scene({
            pageId: "ml-1",
            beats: [
              {
                durationSec: 1,
                actions: [
                  { effect: "highlight", target: target.bar("c-bar", "\n") },
                  { effect: "highlight", target: target.mark("c-bar", { label: "  \n  " }) },
                ],
              },
            ],
          }),
        ],
      }),
      compiledTargets,
      VIDEO_PRESETS["1080p"],
    );
    expect(blankRes.diagnostics.map((d) => d.code)).toEqual(["UNKNOWN_TARGET", "UNKNOWN_TARGET"]);
  });
});
