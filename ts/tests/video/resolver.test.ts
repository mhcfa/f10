import { describe, expect, it } from "vitest";

import type { DocumentTargets, NodeTargetInfo, PageTargets } from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import {
  barTarget,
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
import { resolveStoryboard, resolveTargetSelector } from "../../src/video/resolver.js";
import { VIDEO_PRESETS } from "../../src/video/spec.js";
import type { ActionSpec } from "../../src/video/spec.js";
import { solveVideoTimeline } from "../../src/video/timeline.js";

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
          { target: { kind: "tile", itemIndex: 0 }, label: "Core", hasShape: true, hasLabel: true },
          {
            target: { kind: "tile", itemIndex: 1 },
            label: "Adjacent",
            hasShape: true,
            hasLabel: true,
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
          },
          {
            target: { kind: "treemapGroup", groupIndex: 1 },
            label: "APAC",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
            label: "Shared",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "tile", groupIndex: 0, itemIndex: 1 },
            label: "UniqueEU",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "tile", groupIndex: 1, itemIndex: 0 },
            label: "Shared",
            hasShape: true,
            hasLabel: true,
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

    // Table
    {
      id: "tbl",
      kind: "table",
      astPath: "tbl",
      rect: RECT,
      detail: {
        type: "table",
        headerRows: [{ index: 0, firstCellText: "Metric" }],
        bodyRows: [
          { index: 0, kind: "data", firstCellText: "Revenue" },
          { index: 1, kind: "total", firstCellText: "EBITDA" },
        ],
        columns: [
          { index: 0, headerText: "Metric" },
          { index: 1, headerText: "FY26E" },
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
          { index: 0, depth: 0, text: "Parent A" },
          { index: 1, depth: 1, text: "Child A1" },
          { index: 2, depth: 0, text: "Parent B" },
        ],
      },
    },
    // Diagram with edge + bus + named & unnamed labels
    {
      id: "diag",
      kind: "diagram",
      astPath: "diag",
      rect: RECT,
      detail: {
        type: "diagram",
        connectors: [
          {
            kind: "edge",
            index: 0,
            fromAnchor: "a",
            toAnchor: "b",
            labels: [{ index: 0, elementId: "lbl-text" }, { index: 1 }],
          },
          {
            kind: "bus",
            index: 1,
            fromAnchor: "hub",
            labels: [{ index: 0, elementId: "lbl-box" }],
            branches: [
              { index: 0, toAnchor: "leaf-1", labels: [{ index: 0 }] },
              { index: 1, toAnchor: "leaf-2", labels: [] },
            ],
          },
        ],
      },
    },
  ];

  const page: PageTargets = {
    page: 1,
    pageId: "p1",
    size: { width: 960, height: 540 },
    nodes,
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
      [nodeTarget("title"), { type: "node", id: "title" }],
      [
        chartRoleTarget("c-timeline", "data"),
        { type: "chartRole", id: "c-timeline", role: "data" },
      ],
      [
        barTarget("c-timeline", "Q2", "shape"),
        {
          type: "chart",
          id: "c-timeline",
          target: { kind: "bar", categoryIndex: 1 },
          part: "shape",
        },
      ],
      [
        barTarget("c-hbars", "South"),
        { type: "chart", id: "c-hbars", target: { kind: "bar", categoryIndex: 1 } },
      ],
      [
        groupedBarTarget("c-grouped", { category: "FY25", series: "Plan" }),
        {
          type: "chart",
          id: "c-grouped",
          target: { kind: "groupedBar", categoryIndex: 1, seriesIndex: 1 },
        },
      ],
      [
        seriesTarget("c-hgrouped", "2025"),
        { type: "chart", id: "c-hgrouped", target: { kind: "series", seriesIndex: 1 } },
      ],
      [
        stackedSegmentTarget("c-stacked", { category: "Q2", series: "Add-on" }),
        {
          type: "chart",
          id: "c-stacked",
          target: { kind: "stackedSegment", categoryIndex: 1, seriesIndex: 1 },
        },
      ],
      [
        stackCategoryTarget("c-hstacked", "B"),
        { type: "chart", id: "c-hstacked", target: { kind: "stackCategory", categoryIndex: 1 } },
      ],
      [
        bridgeStepTarget("c-bridge", "FX"),
        { type: "chart", id: "c-bridge", target: { kind: "bridgeStep", stepIndex: 2 } },
      ],
      [
        seriesTarget("c-lines", "Upside"),
        { type: "chart", id: "c-lines", target: { kind: "series", seriesIndex: 1 } },
      ],
      [
        seriesTarget("c-area", "Cloud"),
        { type: "chart", id: "c-area", target: { kind: "series", seriesIndex: 0 } },
      ],
      [
        rangeTarget("c-ff", "Comps"),
        { type: "chart", id: "c-ff", target: { kind: "range", rangeIndex: 1 } },
      ],
      [
        xyPointTarget("c-scatter", { series: "Peers", point: "Beta" }),
        {
          type: "chart",
          id: "c-scatter",
          target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 1 },
        },
      ],
      [
        xyPointTarget("c-bubble", { series: 0, point: "APAC" }),
        {
          type: "chart",
          id: "c-bubble",
          target: { kind: "xyPoint", seriesIndex: 0, pointIndex: 0 },
        },
      ],
      [
        sliceTarget("c-pie", "Software"),
        { type: "chart", id: "c-pie", target: { kind: "slice", sliceIndex: 1 } },
      ],
      [
        sliceTarget("c-donut", "Partner"),
        { type: "chart", id: "c-donut", target: { kind: "slice", sliceIndex: 1 } },
      ],
      [
        donutCenterTarget("c-donut"),
        { type: "chart", id: "c-donut", target: { kind: "donutCenter" } },
      ],
      [
        tileTarget("c-treemap", "Adjacent"),
        { type: "chart", id: "c-treemap", target: { kind: "tile", itemIndex: 1 } },
      ],
      [
        treemapGroupTarget("c-gtreemap", "APAC"),
        { type: "chart", id: "c-gtreemap", target: { kind: "treemapGroup", groupIndex: 1 } },
      ],
      [
        tileTarget("c-gtreemap", { group: "APAC", item: "Shared" }),
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 1, itemIndex: 0 } },
      ],
      [
        tileTarget("c-gtreemap", "UniqueEU"),
        { type: "chart", id: "c-gtreemap", target: { kind: "tile", groupIndex: 0, itemIndex: 1 } },
      ],
      [
        sankeyStageTarget("c-sankey", "Profit"),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyStage", stageIndex: 1 } },
      ],
      [
        sankeyNodeTarget("c-sankey", "rev_b"),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyNode", nodeId: "rev_b" } },
      ],
      [
        sankeyNodeTarget("c-sankey", { label: "EBITDA" }),
        { type: "chart", id: "c-sankey", target: { kind: "sankeyNode", nodeId: "ebitda" } },
      ],
      [
        sankeyLinkTarget("c-sankey", { sourceId: "rev_a", targetId: "ebitda" }),
        {
          type: "chart",
          id: "c-sankey",
          target: { kind: "sankeyLink", sourceId: "rev_a", targetId: "ebitda" },
        },
      ],
      // Marks (Cartesian + XY)
      [
        markTarget("c-timeline", 0),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 0 } },
      ],
      [
        markTarget("c-timeline", { kind: "referenceLine", index: 1 }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 7 } },
      ],
      [
        markTarget("c-timeline", { kind: "growthArrow" }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 5 } },
      ],
      [
        markTarget("c-timeline", { label: "Target", kind: "callout" }),
        { type: "chart", id: "c-timeline", target: { kind: "mark", markIndex: 8 } },
      ],
      [
        markTarget("c-scatter", { kind: "callout" }),
        { type: "chart", id: "c-scatter", target: { kind: "mark", markIndex: 3 } },
      ],
      // Table, list, diagram
      [tableHeaderRowTarget("tbl", "Metric"), { type: "tableHeaderRow", id: "tbl", index: 0 }],
      [tableBodyRowTarget("tbl", "EBITDA"), { type: "tableBodyRow", id: "tbl", index: 1 }],
      [tableColumnTarget("tbl", "FY26E"), { type: "tableColumn", id: "tbl", index: 1 }],
      [listItemTarget("lst", "Child A1"), { type: "listItem", id: "lst", index: 1 }],
      [
        diagramConnectorTarget("diag", { fromAnchor: "a", toAnchor: "b" }),
        { type: "diagramConnector", id: "diag", index: 0 },
      ],
      [
        diagramConnectorTarget("diag", { fromAnchor: "hub" }),
        { type: "diagramConnector", id: "diag", index: 1 },
      ],
      [
        diagramBusBranchTarget("diag", { fromAnchor: "hub" }, "leaf-2"),
        { type: "diagramBusBranch", id: "diag", connectorIndex: 1, branchIndex: 1 },
      ],
      // Diagram connector label WITH elementId normalizes to canonical { type: "node", id }!
      [
        diagramConnectorLabelTarget("diag", { connector: 0, label: 0 }),
        { type: "node", id: "lbl-text" },
      ],
      [
        diagramConnectorLabelTarget("diag", { connector: 0, label: { elementId: "lbl-text" } }),
        { type: "node", id: "lbl-text" },
      ],
      // Diagram connector label WITHOUT elementId stays diagramConnectorLabel
      [
        diagramConnectorLabelTarget("diag", { connector: 0, label: 1 }),
        { type: "diagramConnectorLabel", id: "diag", connectorIndex: 0, labelIndex: 1 },
      ],
      [
        diagramConnectorLabelTarget("diag", {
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
      if (res.ok) {
        expect(res.frameTarget).toEqual(expected);
      }
    }
  });

  it("reports UNKNOWN_TARGET and AMBIGUOUS_TARGET accurately with candidate details", () => {
    const unknownCases = [
      nodeTarget("missing"),
      barTarget("title", 0), // node-kind mismatch
      donutCenterTarget("c-donut-empty"), // donut without center
      tileTarget("c-treemap", { group: 0, item: 0 }), // group forbidden on ungrouped treemap
      tileTarget("c-gtreemap", 0), // numeric item without group on groupedTreemap
      diagramBusBranchTarget("diag", { fromAnchor: "a", toAnchor: "b" }, 0), // branch on edge
      barTarget("c-timeline", 99),
    ];
    for (const sel of unknownCases) {
      const res = resolveTargetSelector(sel, nodeById);
      expect(res.ok).toBe(false);
      if (!res.ok) {
        expect(res.code).toBe("UNKNOWN_TARGET");
      }
    }

    const ambiguousCases = [
      barTarget("c-timeline", "DupCat"),
      markTarget("c-timeline", { kind: "referenceLine" }),
      markTarget("c-timeline", { label: "Target" }),
      tileTarget("c-gtreemap", "Shared"),
      sankeyNodeTarget("c-sankey", { label: "Product" }),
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

describe("action-target compatibility, duplicate entrances & conflicts (Scenario 4)", () => {
  const docTargets = makeRichDocumentTargets();

  it("rejects every incompatible action-target pairing with INCOMPATIBLE_ACTION_TARGET", () => {
    const badActions: readonly ActionSpec[] = [
      { effect: "growBars", target: nodeTarget("c-pie") },
      { effect: "growBars", target: nodeTarget("c-bridge") },
      { effect: "growBars", target: barTarget("c-timeline", 0, "shape") },
      { effect: "growBars", target: seriesTarget("c-lines", 0) },
      { effect: "stepBridge", target: nodeTarget("c-timeline") },
      { effect: "typewriter", target: nodeTarget("hero-box") },
      { effect: "typewriter", target: nodeTarget("c-timeline") },
      {
        effect: "typewriter",
        target: diagramConnectorLabelTarget("diag", { connector: 1, label: 0 }),
      }, // box label, not text
      {
        effect: "typewriter",
        target: diagramConnectorLabelTarget("diag", { connector: 0, label: 1 }),
      }, // unnamed label
      { effect: "kenBurns", target: nodeTarget("title") },
      { effect: "drawLine", target: markTarget("c-timeline", { kind: "band" }) },
      { effect: "drawLine", target: markTarget("c-timeline", { kind: "pointMarker" }) },
      { effect: "drawLine", target: nodeTarget("diag") },
      { effect: "drawConnector", target: nodeTarget("tbl") },
      { effect: "revealRows", target: nodeTarget("c-timeline") },
      { effect: "focusRow", target: barTarget("c-timeline", 0) },
      { effect: "highlight", target: nodeTarget("title") },
      { effect: "highlight", target: chartRoleTarget("c-timeline", "data") },
      {
        effect: "highlight",
        target: diagramConnectorLabelTarget("diag", { connector: 0, label: 0 }),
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
        { effect: "growBars", target: nodeTarget("c-timeline") },
        { effect: "reveal", target: barTarget("c-timeline", 0) },
      ],
      [
        { effect: "reveal", target: seriesTarget("c-grouped", 0) },
        { effect: "reveal", target: groupedBarTarget("c-grouped", { category: 0, series: 0 }) },
      ],
      [
        { effect: "reveal", target: sankeyStageTarget("c-sankey", 0) },
        { effect: "reveal", target: sankeyNodeTarget("c-sankey", "rev_a") },
      ],
      [
        { effect: "reveal", target: nodeTarget("lbl-text") },
        {
          effect: "reveal",
          target: diagramConnectorLabelTarget("diag", { connector: 0, label: 0 }),
        },
      ],
      [
        { effect: "drawConnector", target: diagramConnectorTarget("diag", 1) },
        { effect: "drawConnector", target: diagramBusBranchTarget("diag", 1, 0) },
      ],
      [
        { effect: "revealRows", target: nodeTarget("tbl") },
        { effect: "reveal", target: tableColumnTarget("tbl", 0) },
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

    // Valid composition: whole chart node reveal + mark drawLine + drawConnector with explicit label entrance
    const validSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "reveal", target: nodeTarget("c-timeline") },
                { effect: "drawLine", target: markTarget("c-timeline", { kind: "growthArrow" }) },
                { effect: "drawConnector", target: diagramConnectorTarget("diag", 0) },
                { effect: "typewriter", target: nodeTarget("lbl-text") },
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

  it("detects CONFLICTING_ACTION for same-beat duplicate attention and overlapping kenBurns", () => {
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              actions: [
                { effect: "highlight", target: tableBodyRowTarget("tbl", 0) },
                { effect: "focusRow", target: tableBodyRowTarget("tbl", 0) },
                { effect: "kenBurns", target: nodeTarget("photo") },
              ],
            },
            {
              actions: [{ effect: "kenBurns", target: nodeTarget("photo"), durationSec: 1 }],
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
                { effect: "growBars", target: nodeTarget("c-pie") },
                { effect: "typewriter", target: nodeTarget("hero-box") },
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
              actions: [{ effect: "growBars", target: nodeTarget("c-timeline") }],
            },
            {
              pauseAfter: 1,
              actions: [{ effect: "reveal", target: barTarget("c-timeline", 0) }],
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

  it("checks dynamic cross-beat bounded kenBurns intervals (overlapping -> CONFLICTING_ACTION, touching [0, 1.5) + [1.5, 2.0) -> clean)", () => {
    // Overlapping: Beat 0 [0, 1.5) runs kenBurns [0, 2.0), Beat 1 [1.5, 3.0) runs kenBurns [1.5, 2.0)
    const overlappingSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [{ effect: "kenBurns", target: nodeTarget("photo"), durationSec: 2.0 }],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [{ effect: "kenBurns", target: nodeTarget("photo"), durationSec: 0.5 }],
            },
          ],
        }),
      ],
    });
    // Static resolver does not flag bounded cross-beat kenBurns; dynamic solver/audit MUST catch it!
    const overlapAudit = auditVideoTimeline({
      storyboard: overlappingSb,
      targets: docTargets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });
    expect(overlapAudit.hasErrors).toBe(true);
    expect(
      overlapAudit.diagnostics.some(
        (d) => d.code === "CONFLICTING_ACTION" && d.beatIndex === 1 && d.severity === "error",
      ),
    ).toBe(true);
    expect(() =>
      solveVideoTimeline({
        storyboard: overlappingSb,
        targets: docTargets,
        video: { widthPx: 1280, heightPx: 720, fps: 10 },
      }),
    ).toThrow(F10Error);

    // Touching half-open intervals [0, 1.5) + [1.5, 2.0) -> clean!
    const touchingSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "kenBurns",
                  target: nodeTarget("photo"),
                  fromScale: 1.0,
                  toScale: 1.05,
                  durationSec: 1.5,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "kenBurns",
                  target: nodeTarget("photo"),
                  fromScale: 1.05,
                  toScale: 1.1,
                  durationSec: 0.5,
                },
              ],
            },
          ],
        }),
      ],
    });
    const touchingAudit = auditVideoTimeline({
      storyboard: touchingSb,
      targets: docTargets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });
    expect(touchingAudit.hasErrors).toBe(false);
    expect(touchingAudit.diagnostics.some((d) => d.code === "CONFLICTING_ACTION")).toBe(false);
    const tl = solveVideoTimeline({
      storyboard: touchingSb,
      targets: docTargets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });
    expect(tl.totalFrames).toBe(30);
  });

  it("validates mode: 'slot' caption targets, marks slot + childId referenced, and rejects actions on slot or child text (Scenario 6)", () => {
    const slotTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "hero", kind: "box", astPath: "hero", rect: RECT },
            {
              id: "cap-slot",
              kind: "box",
              astPath: "cap-slot",
              rect: { x: 0, y: 486, width: 960, height: 54 },
              textFillSlot: {
                innerRect: { x: 24, y: 492, width: 912, height: 42 },
                childId: "cap-text",
              },
            },
            {
              id: "cap-text",
              kind: "text",
              astPath: "cap-slot.child",
              rect: { x: 24, y: 492, width: 912, height: 42 },
            },
            { id: "box-no-slot", kind: "box", astPath: "box-no-slot", rect: RECT },
            { id: "leaf-text", kind: "text", astPath: "leaf-text", rect: RECT },
          ],
        },
      ],
    };

    // 1. Valid slot target marks BOTH slot id and textFillSlot.childId as referenced (zero UNREFERENCED_TARGET for them)
    const validSlotSb = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0",
              caption: "Hello slot",
              durationSec: 1.0,
              actions: [
                { effect: "reveal", target: nodeTarget("hero") },
                { effect: "reveal", target: nodeTarget("box-no-slot") },
                { effect: "reveal", target: nodeTarget("leaf-text") },
              ],
            },
          ],
        }),
      ],
    });
    const validRes = resolveStoryboard(validSlotSb, slotTargets, VIDEO_PRESETS["1080p"]);
    expect(validRes.diagnostics).toEqual([]);
    expect(validRes.unreferencedTargets).toEqual([]);

    // 2. Missing slot target -> UNKNOWN_TARGET
    const missingSlotSb = storyboard({
      captions: { mode: "slot", target: "does-not-exist" },
      scenes: [scene({ pageId: "p1", beats: [{ pauseAfter: 1 }] })],
    });
    const missingRes = resolveStoryboard(missingSlotSb, slotTargets, VIDEO_PRESETS["1080p"]);
    expect(
      missingRes.diagnostics.some(
        (d) =>
          d.code === "UNKNOWN_TARGET" &&
          d.severity === "error" &&
          d.target === "does-not-exist" &&
          d.sceneIndex === 0,
      ),
    ).toBe(true);

    // 3. Non-slot targets (box without textFillSlot, text leaf) -> INCOMPATIBLE_ACTION_TARGET even on silent scenes
    for (const badTarget of ["box-no-slot", "leaf-text"]) {
      const nonSlotSb = storyboard({
        captions: { mode: "slot", target: badTarget },
        scenes: [scene({ pageId: "p1", beats: [{ pauseAfter: 1 }] })],
      });
      const nonSlotRes = resolveStoryboard(nonSlotSb, slotTargets, VIDEO_PRESETS["1080p"]);
      expect(
        nonSlotRes.diagnostics.some(
          (d) =>
            d.code === "INCOMPATIBLE_ACTION_TARGET" &&
            d.severity === "error" &&
            d.target === badTarget,
        ),
      ).toBe(true);
    }

    // 4. Actions targeting either the slot box id OR its named textFillSlot.childId -> CONFLICTING_ACTION
    const conflictSb = storyboard({
      captions: { mode: "slot", target: "cap-slot" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b-conflict",
              caption: "Conflicting actions",
              durationSec: 1.0,
              actions: [
                { effect: "reveal", target: nodeTarget("cap-slot") },
                { effect: "typewriter", target: nodeTarget("cap-text") },
              ],
            },
          ],
        }),
      ],
    });
    const conflictRes = resolveStoryboard(conflictSb, slotTargets, VIDEO_PRESETS["1080p"]);
    const conflictDiags = conflictRes.diagnostics.filter((d) => d.code === "CONFLICTING_ACTION");
    expect(conflictDiags).toHaveLength(2);
    expect(conflictDiags.map((d) => d.target)).toEqual(["cap-slot", "cap-text"]);
  });
});
