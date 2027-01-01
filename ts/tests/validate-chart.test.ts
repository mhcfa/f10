import { describe, expect, it } from "vitest";

import { timelineBars } from "../src/builders-chart.js";
import { F10Error, isF10Error } from "../src/errors.js";
import { normalizeAxisLimitsInput } from "../src/shorthands.js";
import type { DocumentSpec, NodeSpec } from "../src/spec.js";
import {
  normalizeAxisLimitsSpec,
  normalizeBandSpan,
  normalizeBarHighlight,
  normalizeBarSeries,
  normalizeBubblePoint,
  normalizeBubbleSeries,
  normalizeBubbleSpec,
  normalizeChartMark,
  normalizeChartSpec,
  normalizeDonutSpec,
  normalizeFootballFieldRange,
  normalizeFootballFieldSpec,
  normalizeGroupedBarsSpec,
  normalizeGroupedHorizontalBarsSpec,
  normalizeGroupedTreemapSpec,
  normalizeHorizontalBarsSpec,
  normalizeLineOverlayAxis,
  normalizePieSlice,
  normalizePieSpec,
  normalizeSankeyLink,
  normalizeSankeyNode,
  normalizeSankeySpec,
  normalizeSankeyStage,
  normalizeScatterPoint,
  normalizeScatterSeries,
  normalizeScatterSpec,
  normalizeSparseValuesArray,
  normalizeStackedAreaSpec,
  normalizeStackedHorizontalBarsSpec,
  normalizeStackedTimelineBarsSpec,
  normalizeTimelineBarsSpec,
  normalizeTreemapGroup,
  normalizeTreemapItem,
  normalizeTreemapSpec,
  normalizeVarianceBridgeSpec,
  normalizeVarianceBridgeStep,
  normalizeXyBandSpan,
  normalizeXyChartMark,
  normalizeXyLinePoint,
  normalizeXyLineSeries,
  normalizeXyLinesSpec,
} from "../src/validate-chart.js";
import {
  assertFiniteDocumentSpec,
  normalizeFiniteF64,
  serializeDocumentSpec,
} from "../src/validate.js";
import {
  assertChartNode,
  assertNonNullObject,
  baseDoc,
  expectInvalidValueAt,
} from "./helpers/assertions.js";

describe("Scenario 4: Field-aware f64 finiteness and chart sub-spec normalizers", () => {
  it("normalizes finite f64 values including > f32::MAX and -0, and rejects NaN/±Infinity", () => {
    const zero = normalizeFiniteF64(-0, "spec.values[0]");
    expect(Object.is(zero, 0)).toBe(true);
    expect(Object.is(zero, -0)).toBe(false);
    expect(normalizeFiniteF64(1e39, "v")).toBe(1e39);
    expect(normalizeFiniteF64(1e100, "v")).toBe(1e100);
    expect(normalizeFiniteF64(-1e100, "v")).toBe(-1e100);
    expect(normalizeFiniteF64(Number.MAX_VALUE, "v")).toBe(Number.MAX_VALUE);
    expect(normalizeFiniteF64(-Number.MAX_VALUE, "v")).toBe(-Number.MAX_VALUE);

    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expectInvalidValueAt(() => normalizeFiniteF64(bad, "spec.values[2]"), "spec.values[2]");
    }

    let caughtNoPath: unknown;
    try {
      normalizeFiniteF64(Number.POSITIVE_INFINITY);
    } catch (err) {
      caughtNoPath = err;
    }
    expect(caughtNoPath).toBeInstanceOf(F10Error);
    if (isF10Error(caughtNoPath)) {
      expect(caughtNoPath.code).toBe("INVALID_VALUE");
      expect(Object.hasOwn(caughtNoPath, "astPath")).toBe(false);
    }
  });

  it("accepts f64 values > f32::MAX, normalizes -0, and preserves null on canonical chart fields across root and all 5 containers", () => {
    const barsChart: NodeSpec = {
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["A", "B", "C"],
        values: [-1e100, -0, 1e100],
        yLim: { min: -2e100, max: 2e100 },
        marks: [
          { type: "referenceLine", value: 1.5e100, label: "Cap" },
          { type: "callout", categoryIndex: 2, value: -0, text: "Zero" },
        ],
      },
    };

    const linesChart: NodeSpec = {
      type: "chart",
      spec: {
        type: "multiScenarioLines",
        categories: ["Q1", "Q2", "Q3"],
        series: [
          { name: "Base", values: [1e100, null, -0] },
          { name: "Downside", values: [null, -1e100, 5e99] },
        ],
        yLim: { min: -1.5e100, max: 1.5e100 },
        marks: [
          { type: "referenceLine", value: -0 },
          { type: "callout", categoryIndex: 1, value: -1e100, text: "Trough" },
        ],
      },
    };

    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        // 1. Page root
        { type: "page", root: barsChart },
        // 2. Nested inside box -> stack -> row -> grid -> layer
        {
          type: "page",
          root: {
            type: "box",
            child: {
              type: "stack",
              children: [
                {
                  node: {
                    type: "row",
                    children: [
                      {
                        node: {
                          type: "grid",
                          columns: [{ type: "fr", weight: 1 }],
                          children: [
                            {
                              node: {
                                type: "layer",
                                children: [{ node: linesChart }, { node: barsChart }],
                              },
                            },
                          ],
                        },
                      },
                    ],
                  },
                },
              ],
            },
          },
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    const parsed: unknown = JSON.parse(serializeDocumentSpec(doc));
    expect(parsed).toEqual(normalized);

    const rootChart = assertChartNode(normalized.pages[0]?.root, "page 0 root");
    expect(rootChart.spec.type).toBe("timelineBars");
    if (rootChart.spec.type !== "timelineBars") {
      expect.unreachable("expected timelineBars chart");
    }
    expect(rootChart.spec.values).toEqual([-1e100, 0, 1e100]);
    expect(Object.is(rootChart.spec.values[1], 0)).toBe(true);
    expect(rootChart.spec.yLim).toEqual({ min: -2e100, max: 2e100 });
    const m0 = rootChart.spec.marks?.[0];
    const m1 = rootChart.spec.marks?.[1];
    expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1.5e100);
    expect(Object.is(m1?.type === "callout" ? m1.value : undefined, 0)).toBe(true);

    // Check deeply nested multiScenarioLines preserves sparse null and normalizes -0 -> +0.
    const page2Root = normalized.pages[1]?.root;
    expect(page2Root?.type).toBe("box");
    if (page2Root?.type !== "box") {
      expect.unreachable("expected box on page 2 root");
    }
    const page2Stack = page2Root.child;
    expect(page2Stack?.type).toBe("stack");
    if (page2Stack?.type !== "stack") {
      expect.unreachable("expected stack inside page 2 box");
    }
    const page2Row = page2Stack.children[0]?.node;
    expect(page2Row?.type).toBe("row");
    if (page2Row?.type !== "row") {
      expect.unreachable("expected row inside page 2 stack");
    }
    const page2Grid = page2Row.children[0]?.node;
    expect(page2Grid?.type).toBe("grid");
    if (page2Grid?.type !== "grid") {
      expect.unreachable("expected grid inside page 2 row");
    }
    const page2Layer = page2Grid.children[0]?.node;
    expect(page2Layer?.type).toBe("layer");
    if (page2Layer?.type !== "layer") {
      expect.unreachable("expected layer inside page 2 grid");
    }
    const nestedLines = assertChartNode(page2Layer.children[0]?.node, "nestedLines");
    expect(nestedLines.spec.type).toBe("multiScenarioLines");
    if (nestedLines.spec.type !== "multiScenarioLines") {
      expect.unreachable("expected multiScenarioLines chart inside page 2 layer");
    }
    expect(nestedLines.spec.series[0]?.values).toEqual([1e100, null, 0]);
    expect(Object.is(nestedLines.spec.series[0]?.values[2], 0)).toBe(true);
    expect(nestedLines.spec.series[1]?.values).toEqual([null, -1e100, 5e99]);
    const lm0 = nestedLines.spec.marks?.[0];
    const lm1 = nestedLines.spec.marks?.[1];
    expect(Object.is(lm0?.type === "referenceLine" ? lm0.value : undefined, 0)).toBe(true);
    expect(lm1?.type === "callout" ? lm1.value : undefined).toBe(-1e100);

    // Order-independence: `values` appearing before `type` on ChartSpec still uses f64.
    const valuesFirstChart = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              values: [1e100],
              categories: ["A"],
              type: "timelineBars",
            },
          },
        },
      ],
    };
    const serializedOrderIndependent: unknown = Reflect.apply(serializeDocumentSpec, undefined, [
      valuesFirstChart,
    ]);
    expect(typeof serializedOrderIndependent).toBe("string");
    if (typeof serializedOrderIndependent === "string") {
      expect(JSON.parse(serializedOrderIndependent)).toMatchObject({
        pages: [{ root: { spec: { values: [1e100] } } }],
      });
    }
  });

  it("rejects NaN/±Infinity on chart f64 fields with exact 0-based astPath", () => {
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1, Number.NaN],
            },
          }),
        ),
      "pages[0].root.spec.values[1]",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "box",
            child: {
              type: "chart",
              spec: {
                type: "multiScenarioLines",
                categories: ["A", "B"],
                series: [{ name: "S", values: [null, Number.POSITIVE_INFINITY] }],
              },
            },
          }),
        ),
      "pages[0].root.child.spec.series[0].values[1]",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              yLim: { min: 0, max: Number.NEGATIVE_INFINITY },
            },
          }),
        ),
      "pages[0].root.spec.yLim.max",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "referenceLine", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              marks: [
                { type: "callout", categoryIndex: 0, value: Number.POSITIVE_INFINITY, text: "x" },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );
  });

  it("still enforces f32 range on Theme.chart, integer chart metadata, unknown marks, and non-chart fields named values/yLim/value", () => {
    // Theme.chart numeric field -> f32
    const badChartThemeDoc: DocumentSpec = {
      ...baseDoc(),
      themes: {
        light: {
          colors: { ink: "#111827", bg: "#ffffff" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
          chart: {
            fontRole: "sans",
            series: ["ink"],
            actualColor: "ink",
            forecastColor: "ink",
            positiveColor: "ink",
            negativeColor: "ink",
            mutedBarColor: "ink",
            axisColor: "ink",
            gridColor: "ink",
            labelColor: "ink",
            mutedLabelColor: "ink",
            forecastZoneFill: "bg",
            legendCardFill: "bg",
            legendCardBorder: "ink",
            calloutFill: "bg",
            referenceLineColor: "ink",
            markerHaloColor: "bg",
            compactThresholds: { narrowWidth: 260, shortHeight: 150 },
            minPlotSize: { width: 1e39, height: 50 },
            typography: {
              regular: { tickSize: 8, axisLabelSize: 8, valueSize: 8, legendSize: 8 },
              compact: { tickSize: 7, axisLabelSize: 7, valueSize: 7, legendSize: 7 },
            },
          },
        },
      },
    };
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badChartThemeDoc),
      'themes["light"].chart.minPlotSize.width',
    );

    // Chart integer metadata fields (`forecastStart`, `legendNcol`, `categoryIndex`) -> f32
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              forecastStart: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.forecastStart",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "callout", categoryIndex: 1e39, value: 1e100, text: "hi" }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // Unknown mark type `value` -> f32
    const unknownMarkDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", value: 1e39 }],
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownMarkDoc]),
      "pages[0].root.spec.marks[0].value",
    );

    // Non-chart objects with `values`, `yLim`, or `value` remain f32-checked.
    const boxWithValues = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", values: [1e39] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithValues]),
      "pages[0].root.values[0]",
    );

    const boxWithYLim = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", yLim: { min: 1e39, max: 2e39 } } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithYLim]),
      "pages[0].root.yLim.min",
    );

    const boxWithValue = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", value: 1e39 } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithValue]),
      "pages[0].root.value",
    );

    const gridPtTrack = baseDoc({
      type: "grid",
      columns: [{ type: "pt", value: 1e39 }],
      children: [],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(gridPtTrack),
      "pages[0].root.columns[0].value",
    );

    // Direct `values` directly on ChartNodeSpec (outside `spec`) stays f32-checked.
    const chartDirectValues = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", values: [1e39] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [chartDirectValues]),
      "pages[0].root.values[0]",
    );
  });

  it("preserves unknown own properties and __proto__ keys inside chart specs without prototype mutation", () => {
    const rawJson = JSON.stringify({
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        light: {
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
        },
      },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["FY24"],
              values: [1e100],
              extraChartField: true,
              marks: [{ type: "referenceLine", value: -1e100, extraMarkField: 1 }],
            },
          },
        },
      ],
    }).replace('"extraChartField":true', '"extraChartField":true,"__proto__":{"chartProto":true}');

    const parsedDoc: unknown = JSON.parse(rawJson);
    const normalized: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [parsedDoc]);
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [parsedDoc]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain('"extraChartField":true');
      expect(serialized).toContain('"__proto__":{"chartProto":true}');
      expect(serialized).toContain('"extraMarkField":1');
    }

    const normObj = assertNonNullObject(normalized, "normalized");
    const pages: unknown = Reflect.get(normObj, "pages");
    expect(Array.isArray(pages)).toBe(true);
    if (!Array.isArray(pages)) {
      expect.unreachable("expected normalized.pages array");
    }
    const page0 = assertNonNullObject(pages[0], "pages[0]");
    const root = assertNonNullObject(Reflect.get(page0, "root"), "pages[0].root");
    const specObj = assertNonNullObject(Reflect.get(root, "spec"), "pages[0].root.spec");
    expect(Object.getPrototypeOf(specObj)).toBe(Object.prototype);
    expect(Object.hasOwn(specObj, "__proto__")).toBe(true);
  });

  it("validates focused chart normalizers for tuples, canonical yLim, tags, cycles, sparse holes, and empty marks omission", () => {
    expect(normalizeAxisLimitsInput([-0, 1e100], "yLim")).toEqual({ min: 0, max: 1e100 });
    expect(Object.is(normalizeAxisLimitsInput([-0, 10], "yLim").min, 0)).toBe(true);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeAxisLimitsInput, undefined, [[0], "yLim"]),
      "yLim",
    );
    expectInvalidValueAt(() => normalizeAxisLimitsInput([Number.NaN, 10], "yLim"), "yLim.min");

    // Canonical normalizers reject raw tuple shorthand.
    expectInvalidValueAt(
      () => Reflect.apply(normalizeAxisLimitsSpec, undefined, [[0, 10], "yLim"]),
      "yLim",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["A"], values: [1], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );

    expect(
      normalizeChartMark({ type: "referenceLine", value: -0, label: "Target" }, "marks[0]"),
    ).toEqual({ type: "referenceLine", value: 0, label: "Target" });
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [{ type: "sparkline", value: 1 }, "marks[0]"]),
      "marks[0].type",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [{ type: "band" }, "marks[0]"]),
      "marks[0].span",
    );
    const badBandKeyErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [{ type: "band", value: 1 }, "marks[0]"]),
      "marks[0].value",
    );
    expect(badBandKeyErr.message).toContain("(expected one of:");

    const normalizedBars = normalizeChartSpec(
      {
        type: "timelineBars",
        categories: ["A"],
        values: [1e100],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(normalizedBars, "marks")).toBe(false);

    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [{ type: "unknownChart" }, "spec"]),
      "spec.type",
    );

    // Genuine self-referential cycles trigger the `seen` cycle guard directly.
    const cyclicLines: {
      type: "multiScenarioLines";
      categories: string[];
      series: unknown[];
    } = {
      type: "multiScenarioLines",
      categories: ["A"],
      series: [],
    };
    cyclicLines.series.push(cyclicLines);
    const seriesCycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicLines, "spec"]),
      "spec.series[0]",
    );
    expect(seriesCycleErr.message).toMatch(/cyclic reference/);

    const cyclicBars: {
      type: "timelineBars";
      categories: string[];
      values: number[];
      yLim?: unknown;
    } = {
      type: "timelineBars",
      categories: ["A"],
      values: [1],
    };
    cyclicBars.yLim = cyclicBars;
    const yLimCycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicBars, "spec"]),
      "spec.yLim",
    );
    expect(yLimCycleErr.message).toMatch(/cyclic reference/);

    // Sparse-array holes are rejected instead of skipped or coerced to `null`.
    const sparseNums: number[] = [];
    sparseNums[0] = 10;
    sparseNums[2] = 30;
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          { type: "timelineBars", categories: ["A", "B", "C"], values: sparseNums },
          "spec",
        ),
      "spec.values[1]",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          {
            type: "multiScenarioLines",
            categories: ["A", "B", "C"],
            series: [{ name: "S", values: sparseNums }],
          },
          "spec",
        ),
      "spec.series[0].values[1]",
    );

    const sparseMarks: unknown[] = [];
    sparseMarks[0] = { type: "referenceLine", value: 10 };
    sparseMarks[2] = { type: "referenceLine", value: 20 };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["A"], values: [1], marks: sparseMarks },
          "spec",
        ]),
      "spec.marks[1]",
    );

    const sparseSeries: unknown[] = [];
    sparseSeries[0] = { name: "S", values: [1] };
    sparseSeries[2] = { name: "T", values: [2] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "multiScenarioLines", categories: ["A"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[1]",
    );
  });

  it("snapshots getter-defined type properties once in cloneFiniteRecord instead of re-invoking per key", () => {
    let nodeTypeReads = 0;
    let specTypeReads = 0;
    let markTypeReads = 0;

    const markWithGetter = {
      get type(): "referenceLine" {
        markTypeReads += 1;
        return "referenceLine";
      },
      value: 1e100,
      label: "Cap",
    };

    const specWithGetter = {
      get type(): "timelineBars" {
        specTypeReads += 1;
        return "timelineBars";
      },
      categories: ["FY24"],
      values: [2e100],
      yLim: { min: 0, max: 3e100 },
      marks: [markWithGetter],
    };

    const chartWithGetter: NodeSpec = {
      get type(): "chart" {
        nodeTypeReads += 1;
        return "chart";
      },
      label: "getter-chart",
      spec: specWithGetter,
    };

    const normalized = assertFiniteDocumentSpec(baseDoc(chartWithGetter));
    expect(nodeTypeReads).toBe(1);
    expect(specTypeReads).toBe(1);
    expect(markTypeReads).toBe(1);

    const root = assertChartNode(normalized.pages[0]?.root, "getter chart root");
    expect(root.spec.type).toBe("timelineBars");
    if (root.spec.type !== "timelineBars") {
      expect.unreachable("expected timelineBars chart");
    }
    expect(root.spec.values).toEqual([2e100]);
    expect(root.spec.yLim).toEqual({ min: 0, max: 3e100 });
    const m0 = root.spec.marks?.[0];
    expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1e100);
  });

  it("normalizes stackedTimelineBars f64 series/yLim/marks, rejects non-finite/sparse/null, and preserves unknown keys", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "stackedTimelineBars",
          categories: ["Q1", "Q2"],
          series: [
            { name: "A", values: [1e100, -0], color: "ink" },
            { name: "B", values: [-2e100, 3e100] },
          ],
          yLim: { min: -3e100, max: 4e100 },
          marks: [
            { type: "referenceLine", value: -0 },
            { type: "callout", categoryIndex: 1, value: 3e100, text: "Hi" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "stackedTimelineBars"
    ) {
      expect(root.child.spec.series[0]?.values).toEqual([1e100, 0]);
      expect(Object.is(root.child.spec.series[0]?.values[1], 0)).toBe(true);
      const m0 = root.child.spec.marks?.[0];
      expect(Object.is(m0?.type === "referenceLine" ? m0.value : undefined, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > stackedTimelineBars");
    }

    // Order-independent `series` before `type` still walks values as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "A", values: [1e100] }],
              categories: ["Q1"],
              type: "stackedTimelineBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1e+100");
    }

    // Non-finite f64 series value and f32 overflow on integer metadata.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1", "Q2"],
              series: [{ name: "A", values: [1, Number.NaN] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own properties pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1e100], extraSeriesKey: 7 }],
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSeriesKey":7');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizers: dense null, sparse holes, tuple yLim rejection, empty marks omission, cycles.
    expect(normalizeBarSeries({ name: "S", values: [-0, 1e100] }, "series[0]")).toEqual({
      name: "S",
      values: [0, 1e100],
    });
    expectInvalidValueAt(
      () => Reflect.apply(normalizeBarSeries, undefined, [{ name: "S", values: [null] }, "s"]),
      "s.values[0]",
    );
    const sparse: number[] = [];
    sparse[0] = 1;
    sparse[2] = 3;
    expectInvalidValueAt(
      () => normalizeBarSeries({ name: "S", values: sparse }, "s"),
      "s.values[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeStackedTimelineBarsSpec, undefined, [
          { categories: ["Q1"], series: [{ name: "S", values: [1] }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );
    const omittedMarks = normalizeChartSpec(
      {
        type: "stackedTimelineBars",
        categories: ["Q1"],
        series: [{ name: "S", values: [1] }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: {
      type: "stackedTimelineBars";
      categories: string[];
      series: unknown[];
    } = { type: "stackedTimelineBars", categories: ["Q1"], series: [] };
    cyclic.series.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes groupedBars f64 series/yLim/marks, rejects non-finite/sparse/null/undefined/non-array/cycles, and preserves unknown keys", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "groupedBars",
          categories: ["Q1", "Q2"],
          series: [
            { name: "A", values: [1e100, -0], color: "ink" },
            { name: "B", values: [-2e100, 3e100] },
          ],
          yLim: { min: -3e100, max: 4e100 },
          marks: [
            { type: "referenceLine", value: -0 },
            { type: "callout", categoryIndex: 1, value: 3e100, text: "Hi" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "groupedBars"
    ) {
      expect(root.child.spec.series[0]?.values).toEqual([1e100, 0]);
      expect(Object.is(root.child.spec.series[0]?.values[1], 0)).toBe(true);
      const m0 = root.child.spec.marks?.[0];
      expect(Object.is(m0?.type === "referenceLine" ? m0.value : undefined, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > groupedBars");
    }

    // Order-independent `series` before `type` still walks values as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "A", values: [1e100] }],
              categories: ["Q1"],
              type: "groupedBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1e+100");
    }

    // Non-finite f64 series values (NaN, ±Infinity) and f32 overflow on legendNcol.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1", "Q2"],
              series: [{ name: "A", values: [1, Number.NaN] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [Number.POSITIVE_INFINITY] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[0]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own properties (including `forecastStart`) pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1e100], extraSeriesKey: 7 }],
              forecastStart: 0,
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSeriesKey":7');
      expect(unknownJson).toContain('"forecastStart":0');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizer: non-array, sparse series hole, null/undefined entry, tuple yLim, empty marks omission, cycles.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: "bad", series: [] },
          "spec",
        ]),
      "spec.categories",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: "bad" },
          "spec",
        ]),
      "spec.series",
    );
    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", values: [1] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [null] },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [undefined] },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [{ name: "S", values: [1] }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );
    const omittedMarks = normalizeChartSpec(
      {
        type: "groupedBars",
        categories: ["Q1"],
        series: [{ name: "S", values: [1] }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: {
      type: "groupedBars";
      categories: string[];
      series: unknown[];
    } = { type: "groupedBars", categories: ["Q1"], series: [] };
    cyclic.series.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes varianceBridge f64 steps/yLim/marks, rejects non-finite/sparse/null/undefined/non-array/cycles, and preserves unknown keys (C02 Scenario 9)", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "varianceBridge",
          steps: [
            { label: "Start", kind: "total", value: -0 },
            { label: "Up", kind: "delta", value: 1e100 },
            { label: "Down", kind: "delta", value: -5e99 },
          ],
          yLim: { min: -0, max: 2e100 },
          legendNcol: 2,
          marks: [
            { type: "referenceLine", value: 1.5e100 },
            { type: "callout", categoryIndex: 1, value: -0, text: "Zero" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    const rootBox = normalized.pages[0]?.root;
    expect(rootBox?.type).toBe("box");
    if (rootBox?.type !== "box") {
      expect.unreachable("expected box root");
    }
    const bridgeChart = assertChartNode(rootBox.child, "varianceBridge chart");
    expect(bridgeChart.spec.type).toBe("varianceBridge");
    if (bridgeChart.spec.type !== "varianceBridge") {
      expect.unreachable("expected varianceBridge chart");
    }
    expect(Object.is(bridgeChart.spec.steps[0]?.value, 0)).toBe(true);
    expect(bridgeChart.spec.steps[1]?.value).toBe(1e100);
    expect(bridgeChart.spec.steps[2]?.value).toBe(-5e99);
    expect(bridgeChart.spec.yLim).toEqual({ min: 0, max: 2e100 });
    expect(Object.is(bridgeChart.spec.yLim?.min, 0)).toBe(true);
    const m0 = bridgeChart.spec.marks?.[0];
    const m1 = bridgeChart.spec.marks?.[1];
    expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1.5e100);
    expect(Object.is(m1?.type === "callout" ? m1.value : undefined, 0)).toBe(true);

    // `legendNcol` and unknown numeric keys remain f32-checked.
    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: 10 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.steps[0].value",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [
              {
                type: "page",
                root: {
                  type: "chart",
                  spec: {
                    type: "varianceBridge",
                    steps: [{ label: "A", kind: "total", value: 1e100, extraStepKey: 1e39 }],
                  },
                },
              },
            ],
          },
        ]),
      "pages[0].root.spec.steps[0].extraStepKey",
    );

    // Unknown own keys pass through serializeDocumentSpec so Rust deny_unknown_fields catches them.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: 1e100, extraStepKey: 3 }],
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraStepKey":3');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizers: -0 -> 0, f64, non-array, sparse hole, null/undefined entry, non-object, tuple yLim, empty marks omission, cycles.
    const normStep = normalizeVarianceBridgeStep(
      { label: "S", kind: "delta", value: -0 },
      "steps[0]",
    );
    expect(Object.is(normStep.value, 0)).toBe(true);
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeStep, undefined, [
          { label: "S", kind: "total", value: null },
          "steps[0]",
        ]),
      "steps[0].value",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeStep, undefined, [
          { label: "S", kind: "total", value: Number.POSITIVE_INFINITY },
          "steps[0]",
        ]),
      "steps[0].value",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: "bad" }, "spec"]),
      "spec.steps",
    );
    const sparseSteps: unknown[] = [];
    sparseSteps[1] = { label: "B", kind: "total", value: 10 };
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: sparseSteps }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [null] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [undefined] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [42] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeSpec, undefined, [
          { steps: [{ label: "A", kind: "total", value: 1 }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );

    const omittedMarks = normalizeChartSpec(
      {
        type: "varianceBridge",
        steps: [{ label: "A", kind: "total", value: 1 }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: { type: "varianceBridge"; steps: unknown[] } = {
      type: "varianceBridge",
      steps: [],
    };
    cyclic.steps.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.steps[0]",
    );
  });
});

describe("C03 Scenario 10 (validate): horizontalBars & groupedHorizontalBars WalkContext f64 boundary", () => {
  it("allows f64 > f32::MAX strictly on values/series[*].values/xLim/marks[*].value and enforces f32 on highlightIndex and unknown yLim", () => {
    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A", "B"],
              values: [-1e100, -0],
              highlightIndex: 0,
              xLim: { min: -2e100, max: 2e100 },
              marks: [
                { type: "referenceLine", value: 1.5e100 },
                { type: "callout", categoryIndex: 1, value: -1e100, text: "Low" },
              ],
            },
          },
        },
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "groupedHorizontalBars",
              categories: ["A", "B"],
              series: [{ name: "S", values: [1e100, -0] }],
              xLim: { min: -0, max: 2e100 },
              marks: [{ type: "referenceLine", value: 5e99 }],
            },
          },
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const hbRoot = assertChartNode(normalized.pages[0]?.root, "horizontalBars root");
    expect(hbRoot.spec.type).toBe("horizontalBars");
    if (hbRoot.spec.type !== "horizontalBars") {
      expect.unreachable("expected horizontalBars chart");
    }
    expect(Object.is(hbRoot.spec.values[1], 0)).toBe(true);

    const ghbRoot = assertChartNode(normalized.pages[1]?.root, "groupedHorizontalBars root");
    expect(ghbRoot.spec.type).toBe("groupedHorizontalBars");
    if (ghbRoot.spec.type !== "groupedHorizontalBars") {
      expect.unreachable("expected groupedHorizontalBars chart");
    }
    expect(Object.is(ghbRoot.spec.series[0]?.values[1], 0)).toBe(true);
    expect(Object.is(ghbRoot.spec.xLim?.min, 0)).toBe(true);

    // Strict f32 on highlightIndex.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A"],
              values: [1],
              highlightIndex: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.highlightIndex",
    );

    // Unknown yLim on horizontalBars and groupedHorizontalBars stays f32-checked (NOT f64).
    for (const chartType of ["horizontalBars", "groupedHorizontalBars"] as const) {
      const unknownYLimDoc = {
        ...baseDoc(),
        pages: [
          {
            type: "page",
            root: {
              type: "chart",
              spec:
                chartType === "horizontalBars"
                  ? { type: chartType, categories: ["A"], values: [1], yLim: { min: 0, max: 1e39 } }
                  : {
                      type: chartType,
                      categories: ["A"],
                      series: [{ name: "S", values: [1] }],
                      yLim: { min: 1e39, max: 2e39 },
                    },
            },
          },
        ],
      };
      expectInvalidValueAt(
        () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownYLimDoc]),
        chartType === "horizontalBars"
          ? "pages[0].root.spec.yLim.max"
          : "pages[0].root.spec.yLim.min",
      );
    }

    // Sparse holes & cycles in focused normalizers.
    const sparseNums: number[] = [];
    sparseNums[1] = 10;
    expectInvalidValueAt(
      () => normalizeHorizontalBarsSpec({ categories: ["A", "B"], values: sparseNums }, "spec"),
      "spec.values[0]",
    );
    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", values: [1] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedHorizontalBarsSpec, undefined, [
          { categories: ["A"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );
    const cyclicHb: {
      type: "horizontalBars";
      categories: string[];
      values: number[];
      xLim?: unknown;
    } = {
      type: "horizontalBars",
      categories: ["A"],
      values: [1],
    };
    cyclicHb.xLim = cyclicHb;
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicHb, "spec"]),
      "spec.xLim",
    );
    const cyclicGhb: { type: "groupedHorizontalBars"; categories: string[]; series: unknown[] } = {
      type: "groupedHorizontalBars",
      categories: ["A"],
      series: [],
    };
    cyclicGhb.series.push(cyclicGhb);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicGhb, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes stackedHorizontalBars f64 series/xLim/marks, preserves segmentLabels, enforces f32 on legendNcol and unknown yLim, and guards sparse/cyclic inputs (Scenario 9)", () => {
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "stackedHorizontalBars",
        categories: ["Eng", "GTM"],
        series: [
          { name: "Core", values: [1e100, -0], color: "accent" },
          { name: "Growth", values: [-5e99, 2e100] },
        ],
        xLim: { min: -1e100, max: 3e100 },
        showTotals: false,
        segmentLabels: "fit",
        marks: [{ type: "referenceLine", value: 1.5e100 }],
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "stackedHorizontalBars") {
      expect(Object.is(root.spec.series[0]?.values[1], 0)).toBe(true);
      expect(root.spec.segmentLabels).toBe("fit");
    } else {
      expect.unreachable("expected chart > stackedHorizontalBars");
    }

    // Strict f32 on legendNcol and unknown yLim on stackedHorizontalBars.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedHorizontalBars",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    const unknownYLimDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedHorizontalBars",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              yLim: { min: 1e39, max: 2e39 },
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownYLimDoc]),
      "pages[0].root.spec.yLim.min",
    );

    // Sparse holes & cyclic reference in normalizeStackedHorizontalBarsSpec / normalizeChartSpec.
    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", values: [1] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeStackedHorizontalBarsSpec, undefined, [
          { categories: ["A"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );
    const cyclicShb: { type: "stackedHorizontalBars"; categories: string[]; series: unknown[] } = {
      type: "stackedHorizontalBars",
      categories: ["A"],
      series: [],
    };
    cyclicShb.series.push(cyclicShb);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicShb, "spec"]),
      "spec.series[0]",
    );
  });

  it("walks footballField ranges/xLim/marks as f64, keeps legendNcol and unknown yLim f32, rejects cycles/sparse/non-array/null midpoint, and preserves unknown keys (C04 Scenario 9)", () => {
    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "box",
            child: {
              type: "chart",
              spec: {
                type: "footballField",
                ranges: [
                  { label: "DCF", low: -1e100, high: 2e100, midpoint: -0, color: "ink" },
                  { label: "Huge", low: 1e100, high: 3e100, midpoint: 2e100 },
                  { label: "Spot", low: -0, high: -0 },
                ],
                xLim: { min: -2e100, max: 4e100 },
                marks: [
                  { type: "referenceLine", value: 1.5e100, label: "Mid" },
                  { type: "callout", categoryIndex: 0, value: -1e100, text: "Low" },
                ],
              },
            },
          },
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "footballField"
    ) {
      expect(Object.is(root.child.spec.ranges[0]?.midpoint, 0)).toBe(true);
      expect(root.child.spec.ranges[1]?.midpoint).toBe(2e100);
      expect(Object.is(root.child.spec.ranges[2]?.low, 0)).toBe(true);
      expect(Object.is(root.child.spec.ranges[2]?.high, 0)).toBe(true);
      expect(root.child.spec.xLim).toEqual({ min: -2e100, max: 4e100 });
    } else {
      expect.unreachable("expected box > chart > footballField");
    }

    // Order-independence: `ranges` appearing before `type` still uses f64.
    const rangesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              ranges: [{ label: "A", low: 1e100, high: 2e100, midpoint: 1.5e100 }],
              type: "footballField",
              extraUnknown: 42,
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [rangesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1.5e+100");
      expect(serialized).toContain('"extraUnknown":42');
    }

    // Strict f32 on legendNcol and unknown yLim (NOT f64).
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    const unknownYLim = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2 }],
              yLim: { min: 0, max: 1e39 },
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownYLim]),
      "pages[0].root.spec.yLim.max",
    );

    // Non-finite low/high/midpoint rejected with exact astPath.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2, midpoint: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.ranges[0].midpoint",
    );

    // Focused normalizers: null midpoint, sparse holes, non-array, cycles, empty marks omission.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldRange, undefined, [
          { label: "A", low: 10, high: 20, midpoint: null },
          "spec.ranges[0]",
        ]),
      "spec.ranges[0].midpoint",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldSpec, undefined, [{ ranges: "not-an-array" }, "spec"]),
      "spec.ranges",
    );
    const sparseRanges: unknown[] = [];
    sparseRanges[1] = { label: "B", low: 10, high: 20 };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldSpec, undefined, [{ ranges: sparseRanges }, "spec"]),
      "spec.ranges[0]",
    );
    const cyclicFf: { type: "footballField"; ranges: unknown[] } = {
      type: "footballField",
      ranges: [],
    };
    cyclicFf.ranges.push(cyclicFf);
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicFf, "spec"]),
      "spec.ranges[0]",
    );
    expect(cycleErr.message).toMatch(/cyclic reference/);

    const noMarks = normalizeFootballFieldSpec(
      { ranges: [{ label: "A", low: -0, high: 1e100 }], marks: [] },
      "spec",
    );
    expect(Object.hasOwn(noMarks, "marks")).toBe(false);
    expect(Object.hasOwn(noMarks, "colorMode")).toBe(false);
    expect(Object.is(noMarks.ranges[0]?.low, 0)).toBe(true);

    // Diverging mode normalizers preserve canonical keys and reject unknown keys strictly.
    const divNorm = normalizeFootballFieldSpec(
      {
        ranges: [
          {
            label: "WACC",
            low: -0,
            high: 150,
            midpoint: 110,
            lowColor: "#15803d",
            highColor: "#b91c1c",
          },
        ],
        colorMode: "diverging",
        lowColor: "#dc2626",
        highColor: "#16a34a",
        midpointColor: "ink",
        lowLabel: "Downside",
        highLabel: "Upside",
        midpointLabel: "Base",
      },
      "spec",
    );
    expect(Object.keys(divNorm)).toEqual([
      "type",
      "ranges",
      "colorMode",
      "lowColor",
      "highColor",
      "midpointColor",
      "lowLabel",
      "highLabel",
      "midpointLabel",
    ]);
    expect(Object.keys(divNorm.ranges[0] ?? {})).toEqual([
      "label",
      "low",
      "high",
      "midpoint",
      "lowColor",
      "highColor",
    ]);
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldRange, undefined, [
          { label: "A", low: 10, high: 20, midpoint: 15, extraColor: "#fff" },
          "spec.ranges[0]",
        ]),
      "spec.ranges[0].extraColor",
    );
  });
});

describe("C05 Scenario 9 (validate): band, pointMarker & labelPlacement WalkContext and normalizers", () => {
  it("allows f64 > f32::MAX on band.span.{start,end} and pointMarker.value, keeps opacity and indices f32, normalizes -0, and rejects cycles/invalid tags", () => {
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["Q1", "Q2", "Q3"],
        values: [10, 20, 30],
        yLim: { min: 0, max: 100 },
        marks: [
          {
            type: "referenceLine",
            value: -0,
            label: "Zero",
            labelPlacement: "legend",
            color: "ink",
            lineStyle: "dashed",
          },
          {
            type: "band",
            span: { type: "value", start: -1e308, end: 1e308 },
            label: "Extreme",
            labelPlacement: "inline",
            color: "#2563eb80",
            opacity: -0,
            edgeStyle: "dotted",
          },
          {
            type: "band",
            span: { type: "category", startIndex: -0, endIndex: 2 },
            label: "Period",
            labelPlacement: "legend",
          },
          {
            type: "pointMarker",
            categoryIndex: -0,
            value: 1e100,
            shape: "diamond",
            label: "Peak",
            labelPlacement: "legend",
            color: "ink",
          },
        ],
      },
    });

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "timelineBars") {
      const [m0, m1, m2, m3] = root.spec.marks ?? [];
      expect(m0?.type === "referenceLine" && Object.is(m0.value, 0)).toBe(true);
      expect(m1?.type === "band" && Object.is(m1.opacity, 0)).toBe(true);
      expect(
        m1?.type === "band" &&
          m1.span.type === "value" &&
          m1.span.start === -1e308 &&
          m1.span.end === 1e308,
      ).toBe(true);
      expect(
        m2?.type === "band" && m2.span.type === "category" && Object.is(m2.span.startIndex, 0),
      ).toBe(true);
      expect(
        m3?.type === "pointMarker" && Object.is(m3.categoryIndex, 0) && m3.value === 1e100,
      ).toBe(true);
    } else {
      expect.unreachable("expected chart > timelineBars");
    }

    // Order-independent span/start before type still walks value span fields as f64.
    const unorderedBand = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              marks: [
                {
                  span: { start: -1e200, end: 1e200, type: "value" },
                  type: "band",
                },
                {
                  value: 2e200,
                  categoryIndex: 0,
                  type: "pointMarker",
                },
              ],
              values: [1],
              categories: ["A"],
              type: "timelineBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [unorderedBand]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("-1e+200");
      expect(serialized).toContain("2e+200");
    }

    // Strict f32 on band.opacity, category span indices, and pointMarker.categoryIndex.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "value", start: 0, end: 1 }, opacity: 1e39 }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].opacity",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "category", startIndex: 1e39, endIndex: 1 } }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].span.startIndex",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "pointMarker", categoryIndex: 1e39, value: 1e100 }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // Non-finite f64 values rejected with exact astPaths.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "value", start: Number.NaN, end: 1 } }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].span.start",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "pointMarker", categoryIndex: 0, value: Number.POSITIVE_INFINITY }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );

    // Focused normalizers: canonical key order, invalid tags, non-objects, and cycles.
    const normBand = normalizeChartMark(
      {
        edgeStyle: "dashed",
        opacity: -0,
        color: "ink",
        labelPlacement: "legend",
        label: "Band",
        span: { end: 1e200, start: -0, type: "value" },
        type: "band",
      },
      "marks[0]",
    );
    expect(Object.keys(normBand)).toEqual([
      "type",
      "span",
      "label",
      "labelPlacement",
      "color",
      "opacity",
      "edgeStyle",
    ]);
    expect(normBand.type).toBe("band");
    if (normBand.type !== "band") {
      expect.unreachable("expected band chart mark");
    }
    expect(Object.keys(normBand.span)).toEqual(["type", "start", "end"]);
    expect(Object.is(normBand.opacity, 0)).toBe(true);

    const normPm = normalizeChartMark(
      {
        color: "ink",
        labelPlacement: "inline",
        label: "Pt",
        shape: "plus",
        value: -0,
        categoryIndex: -0,
        type: "pointMarker",
      },
      "marks[1]",
    );
    expect(Object.keys(normPm)).toEqual([
      "type",
      "categoryIndex",
      "value",
      "shape",
      "label",
      "labelPlacement",
      "color",
    ]);

    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeBandSpan, undefined, [
          { type: "time", start: 0, end: 1 },
          "marks[0].span",
        ]),
      "marks[0].span.type",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeBandSpan, undefined, [null, "marks[0].span"]),
      "marks[0].span",
    );

    const cyclicBand: { type: "band"; span: unknown } = { type: "band", span: null };
    cyclicBand.span = cyclicBand;
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [cyclicBand, "marks[0]"]),
      "marks[0].span.type",
    );
    expect(cycleErr.code).toBe("INVALID_VALUE");

    const cyclicSpan: { type: "band"; span: { type: "value"; start: number; end: number } } = {
      type: "band",
      span: { type: "value", start: 0, end: 1 },
    };
    const seen = new Set<object>([cyclicSpan.span]);
    expectInvalidValueAt(() => normalizeChartMark(cyclicSpan, "marks[0]", seen), "marks[0].span");

    const cyclicDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: { type: "timelineBars", categories: ["A"], values: [1], marks: [cyclicBand] },
          },
        },
      ],
    };
    const docCycleErr = expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [cyclicDoc]),
      "pages[0].root.spec.marks[0].span",
    );
    expect(docCycleErr.message).toMatch(/cyclic reference/);
  });

  it("rejects sparse array holes in raw DocumentSpec without silent null coercion (Scenario 15)", () => {
    const sparseValues: (number | null)[] = [];
    sparseValues[0] = 1;
    sparseValues[2] = 3;
    expect(1 in sparseValues).toBe(false);
    const rawDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["Q1", "Q2", "Q3"],
              series: [{ name: "Base", values: sparseValues }],
            },
          },
        },
      ],
    };
    const err = expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [rawDoc]),
      "pages[0].root.spec.series[0].values[1]",
    );
    expect(err.message).toMatch(/sparse/);
  });

  it("normalizes growthArrow -0 -> 0, preserves f64 precision > f32::MAX, and rejects non-finite/f32-overflowing fields (C06 Scenario 12)", () => {
    const normalized = normalizeChartMark(
      {
        type: "growthArrow",
        startIndex: -0,
        endIndex: 3,
        startValue: -0,
        endValue: 1.75e120,
        label: "+175%",
      },
      "marks[0]",
    );
    expect(normalized).toEqual({
      type: "growthArrow",
      startIndex: 0,
      endIndex: 3,
      startValue: 0,
      endValue: 1.75e120,
      label: "+175%",
    });
    expect(Object.hasOwn(normalized, "color")).toBe(false);
    if (normalized.type === "growthArrow") {
      expect(Object.is(normalized.startIndex, 0)).toBe(true);
      expect(Object.is(normalized.startValue, 0)).toBe(true);
    }

    const withColor = normalizeChartMark(
      {
        type: "growthArrow",
        startIndex: 3,
        endIndex: 0,
        startValue: -2.5e100,
        endValue: -0,
        label: "Flat",
        color: "accent",
      },
      "marks[1]",
    );
    expect(withColor).toEqual({
      type: "growthArrow",
      startIndex: 3,
      endIndex: 0,
      startValue: -2.5e100,
      endValue: 0,
      label: "Flat",
      color: "accent",
    });

    // assertFiniteDocumentSpec preserves f64 startValue / endValue (> f32::MAX) even when keys precede `type`.
    const rawDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1e100, 2e100],
              marks: [
                {
                  startValue: -1e100,
                  endValue: 2e100,
                  startIndex: -0,
                  endIndex: 1,
                  label: "Big",
                  type: "growthArrow",
                },
              ],
            },
          },
        },
      ],
    };
    const walked: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [rawDoc]);
    expect(walked).toMatchObject({
      pages: [
        {
          root: {
            spec: {
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: -1e100,
                  endValue: 2e100,
                  label: "Big",
                },
              ],
            },
          },
        },
      ],
    });

    // Non-finite startValue/endValue and f32-overflowing startIndex/endIndex fail with exact astPath.
    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          {
            type: "growthArrow",
            startIndex: 1e39,
            endIndex: 1,
            startValue: 1,
            endValue: 2,
            label: "x",
          },
          "marks[0]",
        ),
      "marks[0].startIndex",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          {
            type: "growthArrow",
            startIndex: 0,
            endIndex: Number.NaN,
            startValue: 1,
            endValue: 2,
            label: "x",
          },
          "marks[0]",
        ),
      "marks[0].endIndex",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1, 2],
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: Number.NaN,
                  endValue: 2,
                  label: "x",
                },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].startValue",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1, 2],
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 1,
                  endValue: Number.POSITIVE_INFINITY,
                  label: "x",
                },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].endValue",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1, 2],
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 1e39,
                  endIndex: 1,
                  startValue: 1e100,
                  endValue: 2e100,
                  label: "x",
                },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].startIndex",
    );
  });
});

describe("C07 Scenario 11 (validate): lineOverlay WalkContext f64 boundary and normalizers", () => {
  it("normalizes primary & secondary lineOverlay with -0 -> 0, f64 precision, canonical key order, and strict rejections", () => {
    const primary = normalizeChartMark(
      {
        type: "lineOverlay",
        values: [-0, null, 1e100],
        axis: { type: "primary" },
      },
      "marks[0]",
    );
    expect(Object.keys(primary)).toEqual(["type", "values", "axis"]);
    expect(primary).toEqual({
      type: "lineOverlay",
      values: [0, null, 1e100],
      axis: { type: "primary" },
    });
    if (primary.type === "lineOverlay") {
      expect(Object.is(primary.values[0], 0)).toBe(true);
    }

    const secondary = normalizeChartMark(
      {
        showValues: true,
        marker: "diamond",
        lineStyle: "dashed",
        color: "accent",
        label: "Margin",
        axis: {
          domainMode: "zeroAnchored",
          yLim: { min: -0, max: 2e100 },
          valueFmt: "{:.0%}",
          axisLabel: "Margin (%)",
          type: "secondary",
        },
        values: [0.22, null, -0, 1e100],
        type: "lineOverlay",
      },
      "marks[1]",
    );
    expect(Object.keys(secondary)).toEqual([
      "type",
      "values",
      "axis",
      "label",
      "color",
      "lineStyle",
      "marker",
      "showValues",
    ]);
    expect(secondary.type).toBe("lineOverlay");
    if (secondary.type !== "lineOverlay") {
      expect.unreachable("expected lineOverlay chart mark");
    }
    expect(Object.keys(secondary.axis)).toEqual([
      "type",
      "axisLabel",
      "valueFmt",
      "yLim",
      "domainMode",
    ]);
    expect(Object.is(secondary.values[2], 0)).toBe(true);
    expect(secondary.axis.type).toBe("secondary");
    if (secondary.axis.type !== "secondary") {
      expect.unreachable("expected secondary lineOverlay axis");
    }
    expect(secondary.axis.yLim).toEqual({ min: 0, max: 2e100 });
    expect(Object.is(secondary.axis.yLim?.min, 0)).toBe(true);

    // Tuple yLim accepted via normalizeAxisLimitsInput on generic normalizeLineOverlayAxis,
    // rejected on canonical normalizeChartMark.
    const tupleAxis = normalizeLineOverlayAxis(
      { type: "secondary", yLim: [-0, 1] },
      "axis",
      new Set(),
      normalizeAxisLimitsInput,
    );
    expect(tupleAxis).toEqual({ type: "secondary", yLim: { min: 0, max: 1 } });
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: [0.2], axis: { type: "secondary", yLim: [0, 1] } },
          "marks[0]",
        ]),
      "marks[0].axis.yLim",
    );

    // Sparse array holes, undefined, NaN, ±Infinity, non-objects, unknown axis.type, cycles.
    const sparse: (number | null)[] = [];
    sparse[0] = 1;
    sparse[2] = null;
    expectInvalidValueAt(
      () => normalizeSparseValuesArray(sparse, "marks[0]", new Set()),
      "marks[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: [1, undefined], axis: { type: "primary" } },
          "marks[0]",
        ]),
      "marks[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          { type: "lineOverlay", values: [Number.NaN], axis: { type: "primary" } },
          "marks[0]",
        ),
      "marks[0].values[0]",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          {
            type: "lineOverlay",
            values: [Number.POSITIVE_INFINITY],
            axis: { type: "primary" },
          },
          "marks[0]",
        ),
      "marks[0].values[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: "bad", axis: { type: "primary" } },
          "marks[0]",
        ]),
      "marks[0].values",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: [1], axis: "primary" },
          "marks[0]",
        ]),
      "marks[0].axis",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: [1], axis: { type: "tertiary" } },
          "marks[0]",
        ]),
      "marks[0].axis.type",
    );

    const cyclicMark: { type: "lineOverlay"; values: number[]; axis?: unknown } = {
      type: "lineOverlay",
      values: [1],
    };
    cyclicMark.axis = cyclicMark;
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [cyclicMark, "marks[0]"]),
      "marks[0].axis",
    );
    expect(cycleErr.message).toMatch(/cyclic reference/);

    const cyclicAxis: { type: "secondary"; yLim?: unknown } = { type: "secondary" };
    cyclicAxis.yLim = cyclicAxis;
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [
          { type: "lineOverlay", values: [1], axis: cyclicAxis },
          "marks[0]",
        ]),
      "marks[0].axis.yLim",
    );

    // Document-level WalkContext allows f64 (> f32::MAX) on lineOverlay values & secondary axis.yLim,
    // while keeping unknown yLim on primary axis f32-checked and rejecting sparse holes / NaN.
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["Q1", "Q2"],
        values: [10, 20],
        marks: [
          {
            type: "lineOverlay",
            values: [-1e100, -0],
            axis: { type: "primary" },
          },
          {
            type: "lineOverlay",
            values: [null, 2e100],
            axis: {
              type: "secondary",
              yLim: { min: -0, max: 3e100 },
            },
          },
        ],
      },
    });
    const walked = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(walked);
    const root = assertChartNode(walked.pages[0]?.root, "lineOverlay timelineBars root");
    expect(root.spec.type).toBe("timelineBars");
    if (root.spec.type !== "timelineBars") {
      expect.unreachable("expected timelineBars chart");
    }
    const m0 = root.spec.marks?.[0];
    const m1 = root.spec.marks?.[1];
    expect(m0?.type).toBe("lineOverlay");
    expect(m1?.type).toBe("lineOverlay");
    if (m0?.type !== "lineOverlay" || m1?.type !== "lineOverlay") {
      expect.unreachable("expected lineOverlay marks at indices 0 and 1");
    }
    expect(Object.is(m0.values[1], 0)).toBe(true);
    expect(m0.values[0]).toBe(-1e100);
    expect(m1.values).toEqual([null, 2e100]);
    expect(m1.axis.type).toBe("secondary");
    if (m1.axis.type !== "secondary") {
      expect.unreachable("expected secondary axis on mark 1");
    }
    expect(Object.is(m1.axis.yLim?.min, 0)).toBe(true);
    expect(m1.axis.yLim?.max).toBe(3e100);

    const unknownPrimaryYLim = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["Q1"],
              values: [10],
              marks: [
                {
                  type: "lineOverlay",
                  values: [10],
                  axis: { type: "primary", yLim: { min: 0, max: 1e39 } },
                },
              ],
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownPrimaryYLim]),
      "pages[0].root.spec.marks[0].axis.yLim.max",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["Q1", "Q2", "Q3"],
              values: [1, 2, 3],
              marks: [{ type: "lineOverlay", values: sparse, axis: { type: "primary" } }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["Q1"],
              values: [1],
              marks: [
                {
                  type: "lineOverlay",
                  values: [1],
                  axis: { type: "secondary", yLim: { min: 0, max: Number.POSITIVE_INFINITY } },
                },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].axis.yLim.max",
    );
  });

  it("normalizes optional growthArrow startSeriesIndex / endSeriesIndex and rejects non-finite values", () => {
    const omitted = normalizeChartMark(
      {
        type: "growthArrow",
        startIndex: 0,
        endIndex: 1,
        startValue: 10,
        endValue: 20,
        label: "+10",
      },
      "marks[0]",
    );
    expect(Object.hasOwn(omitted, "startSeriesIndex")).toBe(false);
    expect(Object.hasOwn(omitted, "endSeriesIndex")).toBe(false);

    const normalized = normalizeChartMark(
      {
        type: "growthArrow",
        startIndex: 0,
        endIndex: 0,
        startSeriesIndex: -0,
        endSeriesIndex: 1,
        startValue: 10,
        endValue: 25,
        label: "+15",
      },
      "marks[2]",
    );
    expect(normalized).toEqual({
      type: "growthArrow",
      startIndex: 0,
      endIndex: 0,
      startSeriesIndex: 0,
      endSeriesIndex: 1,
      startValue: 10,
      endValue: 25,
      label: "+15",
    });
    if (normalized.type === "growthArrow") {
      expect(Object.is(normalized.startSeriesIndex, 0)).toBe(true);
    }

    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          {
            type: "growthArrow",
            startIndex: 0,
            endIndex: 1,
            startSeriesIndex: Number.NaN,
            startValue: 10,
            endValue: 20,
            label: "+10",
          },
          "marks[2]",
        ),
      "marks[2].startSeriesIndex",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartMark(
          {
            type: "growthArrow",
            startIndex: 0,
            endIndex: 1,
            endSeriesIndex: Number.NEGATIVE_INFINITY,
            startValue: 10,
            endValue: 20,
            label: "+10",
          },
          "marks[2]",
        ),
      "marks[2].endSeriesIndex",
    );
  });
});

describe("C08 Scenario 12 (normalizers): scatter, bubble & XY mark f64 finiteness, cycles, sparse arrays & tag guards", () => {
  it("walks scatter and bubble f64 fields (> f32::MAX, -0 -> 0), keeps f32 fields bounded, preserves unknown keys, and rejects invalid inputs with exact astPath", () => {
    const scatterDoc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "scatter",
          series: [
            {
              name: "A",
              points: [
                { x: -1e100, y: -0, label: "P1" },
                { x: 1e308, y: 2e100 },
              ],
              shape: "square",
            },
          ],
          xLim: { min: -2e100, max: 1e308 },
          yLim: { min: -0, max: 3e100 },
          legendNcol: 2,
          marks: [
            { type: "referenceLine", axis: "x", value: -0 },
            { type: "band", span: { type: "x", start: -1e100, end: 1e100 }, opacity: -0 },
            { type: "band", span: { type: "y", start: -0, end: 2e100 } },
            { type: "pointMarker", x: 1e100, y: -0 },
            { type: "callout", x: -0, y: 1e100, text: "Note" },
          ],
        },
      },
    });
    const normScatter = assertFiniteDocumentSpec(scatterDoc);
    expect(JSON.parse(serializeDocumentSpec(scatterDoc))).toEqual(normScatter);
    const scRoot = normScatter.pages[0]?.root;
    if (
      scRoot?.type === "box" &&
      scRoot.child?.type === "chart" &&
      scRoot.child.spec.type === "scatter"
    ) {
      expect(scRoot.child.spec.series[0]?.points[0]?.x).toBe(-1e100);
      expect(Object.is(scRoot.child.spec.series[0]?.points[0]?.y, 0)).toBe(true);
      expect(scRoot.child.spec.series[0]?.points[1]?.x).toBe(1e308);
      expect(Object.is(scRoot.child.spec.yLim?.min, 0)).toBe(true);
    } else {
      expect.unreachable("expected scatter spec");
    }

    const bubbleDoc = baseDoc({
      type: "chart",
      spec: {
        type: "bubble",
        series: [{ name: "B", points: [{ x: -0, y: 1e100, size: 1e308 }] }],
        sizeMax: 1.5e308,
        fillOpacity: -0,
        xLim: { min: -1e100, max: 1e100 },
        yLim: { min: 0, max: 2e100 },
        marks: [{ type: "referenceLine", axis: "y", value: 1e100 }],
      },
    });
    const normBubble = assertFiniteDocumentSpec(bubbleDoc);
    const bbRoot = normBubble.pages[0]?.root;
    if (bbRoot?.type === "chart" && bbRoot.spec.type === "bubble") {
      expect(Object.is(bbRoot.spec.series[0]?.points[0]?.x, 0)).toBe(true);
      expect(bbRoot.spec.series[0]?.points[0]?.size).toBe(1e308);
      expect(bbRoot.spec.sizeMax).toBe(1.5e308);
      expect(Object.is(bbRoot.spec.fillOpacity, 0)).toBe(true);
    } else {
      expect.unreachable("expected bubble spec");
    }

    // Order-independent key walking (`series` and `marks` before `type`).
    const reordered = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "B", points: [{ x: 1e100, y: 2e100, size: 3e100 }] }],
              sizeMax: 4e100,
              marks: [{ value: 1e100, axis: "x", type: "referenceLine" }],
              type: "bubble",
            },
          },
        },
      ],
    };
    const reorderedJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [reordered]);
    expect(typeof reorderedJson).toBe("string");
    if (typeof reorderedJson === "string") {
      expect(reorderedJson).toContain("3e+100");
      expect(reorderedJson).toContain("4e+100");
    }

    // f32-checked fields reject 1e39 with exact astPath.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "bubble",
              series: [{ name: "B", points: [{ x: 1, y: 2, size: 3 }] }],
              fillOpacity: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.fillOpacity",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "A", points: [{ x: 1, y: 2 }] }],
              marks: [{ type: "band", span: { type: "x", start: 0, end: 1 }, opacity: 1e39 }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].opacity",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "A", points: [{ x: 1, y: 2 }] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    // Scatter points do not treat unknown `size` as f64.
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [
              {
                type: "page",
                root: {
                  type: "chart",
                  spec: {
                    type: "scatter",
                    series: [{ name: "A", points: [{ x: 1e100, y: 2, size: 1e39 }] }],
                  },
                },
              },
            ],
          },
        ]),
      "pages[0].root.spec.series[0].points[0].size",
    );

    // Unknown own keys pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "A", points: [{ x: 1, y: 2, extraPt: 7 }], extraSeries: true }],
              extraChart: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraPt":7');
      expect(unknownJson).toContain('"extraSeries":true');
      expect(unknownJson).toContain('"extraChart":"keep"');
    }

    // Focused normalizers: tags, categorical mark rejection, sparse holes, null/undefined, cycles, empty marks omission.
    expect(normalizeScatterPoint({ x: -0, y: 1e100 }, "p")).toEqual({ x: 0, y: 1e100 });
    expect(normalizeBubblePoint({ x: -0, y: 1, size: 1e100 }, "p")).toEqual({
      x: 0,
      y: 1,
      size: 1e100,
    });
    expect(normalizeScatterSeries({ name: "S", points: [{ x: 1, y: 2 }] }, "s")).toEqual({
      name: "S",
      points: [{ x: 1, y: 2 }],
    });
    expect(normalizeBubbleSeries({ name: "B", points: [{ x: 1, y: 2, size: 3 }] }, "s")).toEqual({
      name: "B",
      points: [{ x: 1, y: 2, size: 3 }],
    });
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyBandSpan, undefined, [
          { type: "category", startIndex: 0, endIndex: 1 },
          "span",
        ]),
      "span.type",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyBandSpan, undefined, [
          { type: "value", start: 0, end: 1 },
          "span",
        ]),
      "span.type",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyChartMark, undefined, [
          {
            type: "growthArrow",
            startIndex: 0,
            endIndex: 1,
            startValue: 1,
            endValue: 2,
            label: "x",
          },
          "marks[0]",
        ]),
      "marks[0].type",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyChartMark, undefined, [
          { type: "lineOverlay", values: [1], axis: { type: "primary" } },
          "marks[1]",
        ]),
      "marks[1].type",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [{ type: "unknownChart" }, "spec"]),
      "spec.type",
    );

    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", points: [{ x: 1, y: 2 }] };
    expectInvalidValueAt(
      () => Reflect.apply(normalizeScatterSpec, undefined, [{ series: sparseSeries }, "spec"]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeBubbleSpec, undefined, [
          { series: [{ name: "B", points: [null] }] },
          "spec",
        ]),
      "spec.series[0].points[0]",
    );

    const emptyMarks = normalizeChartSpec(
      { type: "bubble", series: [{ name: "B", points: [{ x: 1, y: 2, size: 3 }] }], marks: [] },
      "spec",
    );
    expect(Object.hasOwn(emptyMarks, "marks")).toBe(false);

    const cyclic: { type: "bubble"; series: unknown[] } = { type: "bubble", series: [] };
    cyclic.series.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes pie and donut f64 slice values, enforces f32 metadata, and guards sparse/cyclic inputs (C10 Scenario 10)", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "stack",
        children: [
          {
            node: {
              type: "chart",
              spec: {
                type: "pie",
                slices: [
                  { label: "Core", value: 1e100, color: "accent" },
                  { label: "Other", value: -0 },
                ],
                legendLoc: "right",
                legendNcol: 1,
              },
            },
          },
          {
            node: {
              type: "chart",
              spec: {
                type: "donut",
                slices: [{ label: "Total", value: 2.5e100 }],
                innerRadiusRatio: 0.58,
                centerValue: "$2.5",
                centerLabel: "Total",
              },
            },
          },
        ],
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);

    const root = normalized.pages[0]?.root;
    if (root?.type === "box" && root.child?.type === "stack") {
      const pieNode = root.child.children[0]?.node;
      const donutNode = root.child.children[1]?.node;
      if (pieNode?.type === "chart" && pieNode.spec.type === "pie") {
        expect(pieNode.spec.slices[0]?.value).toBe(1e100);
        expect(Object.is(pieNode.spec.slices[1]?.value, 0)).toBe(true);
      } else {
        expect.unreachable("expected pie chart node");
      }
      if (donutNode?.type === "chart" && donutNode.spec.type === "donut") {
        expect(donutNode.spec.slices[0]?.value).toBe(2.5e100);
        expect(donutNode.spec.innerRadiusRatio).toBe(0.58);
      } else {
        expect.unreachable("expected donut chart node");
      }
    } else {
      expect.unreachable("expected box > stack");
    }

    // Order-independence: `slices` before `type` still validates slice values as f64.
    const slicesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              slices: [{ label: "Huge", value: 3e100 }],
              type: "donut",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [slicesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("3e+100");
    }

    // Non-finite f64 slice values fail at exact astPath; f32 fields (`innerRadiusRatio`, `legendNcol`) reject 1e39.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "pie",
              slices: [{ label: "Bad", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.slices[0].value",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "donut",
              slices: [{ label: "A", value: 10 }],
              innerRadiusRatio: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.innerRadiusRatio",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "pie",
              slices: [{ label: "A", value: 10 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own properties pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "pie",
              slices: [{ label: "A", value: 10, extraSlice: 1 }],
              extraPie: true,
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSlice":1');
      expect(unknownJson).toContain('"extraPie":true');
    }

    // Focused normalizers: -0, f64, sparse holes, null elements, and cyclic references.
    expect(normalizePieSlice({ label: "A", value: -0 }, "s")).toEqual({ label: "A", value: 0 });
    expect(normalizePieSpec({ slices: [{ label: "A", value: 1e100 }] }, "spec")).toEqual({
      type: "pie",
      slices: [{ label: "A", value: 1e100 }],
    });
    expect(
      normalizeDonutSpec({ slices: [{ label: "A", value: 1e100 }], innerRadiusRatio: 0.6 }, "spec"),
    ).toEqual({
      type: "donut",
      slices: [{ label: "A", value: 1e100 }],
      innerRadiusRatio: 0.6,
    });

    const sparseSlices: unknown[] = [];
    sparseSlices[1] = { label: "A", value: 1 };
    expectInvalidValueAt(
      () => Reflect.apply(normalizePieSpec, undefined, [{ slices: sparseSlices }, "spec"]),
      "spec.slices[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeDonutSpec, undefined, [{ slices: [null] }, "spec"]),
      "spec.slices[0]",
    );

    const cyclicDonut: { type: "donut"; slices: unknown[] } = { type: "donut", slices: [] };
    cyclicDonut.slices.push(cyclicDonut);
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicDonut, "spec"]),
      "spec.slices[0]",
    );
    expect(cycleErr.message).toMatch(/cyclic reference/);
  });

  it("validates and normalizes categoryLine marks via assertFiniteDocumentSpec, serializeDocumentSpec, and normalizeChartMark", () => {
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["Q1", "Q2", "Q3"],
        values: [10, 20, 30],
        marks: [
          {
            type: "categoryLine",
            categoryIndex: -0,
            position: "start",
            label: "Launch",
            labelPlacement: "inline",
            color: "accent",
            lineStyle: "dashed",
          },
          { type: "categoryLine", categoryIndex: 2 },
        ],
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "timelineBars") {
      const m0 = root.spec.marks?.[0];
      expect(m0?.type === "categoryLine" && Object.is(m0.categoryIndex, 0)).toBe(true);
      expect(root.spec.marks?.[1]).toEqual({ type: "categoryLine", categoryIndex: 2 });
    } else {
      expect.unreachable("expected timelineBars spec");
    }

    // Non-finite and > f32::MAX categoryIndex fail at exact astPath in document walker.
    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 1e39]) {
      expectInvalidValueAt(
        () =>
          assertFiniteDocumentSpec(
            baseDoc({
              type: "chart",
              spec: {
                type: "timelineBars",
                categories: ["Q1", "Q2"],
                values: [10, 20],
                marks: [{ type: "categoryLine", categoryIndex: bad }],
              },
            }),
          ),
        "pages[0].root.spec.marks[0].categoryIndex",
      );
    }

    // Order-independent walking (`categoryIndex` before `type`) still rejects 1e39.
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [
              {
                type: "page",
                root: {
                  type: "chart",
                  spec: {
                    marks: [{ categoryIndex: 1e39, type: "categoryLine" }],
                    categories: ["Q1"],
                    values: [10],
                    type: "timelineBars",
                  },
                },
              },
            ],
          },
        ]),
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // Unknown own keys pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["Q1"],
              values: [10],
              marks: [{ type: "categoryLine", categoryIndex: 0, extraKey: 42 }],
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraKey":42');
    }

    // Focused normalizeChartMark normalizes -0, keeps canonical key order, and rejects invalid values.
    const normFull = normalizeChartMark(
      {
        type: "categoryLine",
        categoryIndex: -0,
        position: "end",
        label: "Cutoff",
        labelPlacement: "legend",
        color: "#dc2626",
        lineStyle: "solid",
      },
      "marks[0]",
    );
    expect(Object.keys(normFull)).toEqual([
      "type",
      "categoryIndex",
      "position",
      "label",
      "labelPlacement",
      "color",
      "lineStyle",
    ]);
    expect(normFull.type === "categoryLine" && Object.is(normFull.categoryIndex, 0)).toBe(true);

    const normMin = normalizeChartMark({ type: "categoryLine", categoryIndex: 1 }, "marks[1]");
    expect(Object.keys(normMin)).toEqual(["type", "categoryIndex"]);

    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, 1e39]) {
      expectInvalidValueAt(
        () => normalizeChartMark({ type: "categoryLine", categoryIndex: bad }, "marks[0]"),
        "marks[0].categoryIndex",
      );
    }

    // XY mark normalizer rejects categoryLine as an unexpected variant.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyChartMark, undefined, [
          { type: "categoryLine", categoryIndex: 0 },
          "marks[0]",
        ]),
      "marks[0].type",
    );
  });

  it("normalizes stackedArea f64 values/yLim, enforces f32 metadata, and guards sparse/cyclic inputs (C11 Scenario 9)", () => {
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "stackedArea",
        categories: ["FY23", "FY24", "FY25E"],
        series: [
          { name: "Core", values: [1e100, -0, 2e100], color: "accent" },
          { name: "Cloud", values: [-0, 50, 1e100] },
        ],
        forecastStart: -0,
        axisLabel: "ARR",
        valueFmt: "${:.0f}M",
        yLim: { min: -0, max: 3e100 },
        fillOpacity: -0,
        endLabels: "nameAndValue",
        legendLoc: "top",
        legendNcol: 2,
        marks: [{ type: "referenceLine", value: 1e100, label: "Cap" }],
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);

    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "stackedArea") {
      expect(root.spec.series[0]?.values[0]).toBe(1e100);
      expect(Object.is(root.spec.series[0]?.values[1], 0)).toBe(true);
      expect(Object.is(root.spec.forecastStart, 0)).toBe(true);
      expect(Object.is(root.spec.yLim?.min, 0)).toBe(true);
      expect(root.spec.yLim?.max).toBe(3e100);
      expect(Object.is(root.spec.fillOpacity, 0)).toBe(true);
    } else {
      expect.unreachable("expected stackedArea chart node");
    }

    // Order-independence: `series` & `yLim` before `type` still normalize values as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "Core", values: [3e100, 4e100] }],
              yLim: { min: 0, max: 5e100 },
              categories: ["Q1", "Q2"],
              type: "stackedArea",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("3e+100");
      expect(serialized).toContain("5e+100");
    }

    // Non-finite f64 series/yLim values & f32 overflow on fillOpacity/forecastStart/legendNcol fail at exact astPath.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [10, Number.NaN] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [10, 20] }],
              yLim: { min: 0, max: Number.POSITIVE_INFINITY },
            },
          }),
        ),
      "pages[0].root.spec.yLim.max",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [10, 20] }],
              fillOpacity: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.fillOpacity",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [10, 20] }],
              forecastStart: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.forecastStart",
    );

    // Unknown own properties pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [10, 20], extraSeries: 1 }],
              extraArea: true,
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSeries":1');
      expect(unknownJson).toContain('"extraArea":true');
    }

    // Focused normalizer handles empty marks omission, sparse holes, and cyclic references.
    const norm = normalizeStackedAreaSpec(
      {
        categories: ["Q1", "Q2"],
        series: [{ name: "Core", values: [-0, 20] }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(norm, "marks")).toBe(false);
    expect(Object.is(norm.series[0]?.values[0], 0)).toBe(true);

    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "Core", values: [10, 20] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeStackedAreaSpec, undefined, [
          { categories: ["Q1", "Q2"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );

    const cyclicArea: { type: "stackedArea"; categories: string[]; series: unknown[] } = {
      type: "stackedArea",
      categories: ["Q1", "Q2"],
      series: [],
    };
    cyclicArea.series.push(cyclicArea);
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicArea, "spec"]),
      "spec.series[0]",
    );
    expect(cycleErr.message).toMatch(/cyclic reference/);
  });

  it("normalizes sankey f64 node/link values, enforces f32 fillOpacity, supports order-independent walking, preserves unknown keys, and rejects sparse/cycles", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "sankey",
          stages: [
            {
              label: "Sources",
              nodes: [{ id: "a", label: "Alpha", value: 1e100, color: "ink" }],
            },
            {
              nodes: [{ id: "b", label: "Beta", value: -0 }],
            },
          ],
          links: [{ source: "a", target: "b", value: 5e99 }],
          fillOpacity: -0,
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (root?.type === "box" && root.child?.type === "chart" && root.child.spec.type === "sankey") {
      expect(root.child.spec.stages[0]?.nodes[0]?.value).toBe(1e100);
      expect(Object.is(root.child.spec.stages[1]?.nodes[0]?.value, 0)).toBe(true);
      expect(root.child.spec.links[0]?.value).toBe(5e99);
      expect(Object.is(root.child.spec.fillOpacity, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > sankey");
    }

    // Order-independent `stages` and `links` before `type` still walk node/link values as f64.
    const stagesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              stages: [
                { nodes: [{ id: "a", label: "A", value: 2e100 }] },
                { nodes: [{ id: "b", label: "B" }] },
              ],
              links: [{ source: "a", target: "b", value: 1e100 }],
              type: "sankey",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [stagesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("2e+100");
      expect(serialized).toContain("1e+100");
    }

    // Non-finite f64 values & f32 overflow on fillOpacity fail with exact astPaths.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "sankey",
              stages: [
                { nodes: [{ id: "a", label: "A", value: Number.NaN }] },
                { nodes: [{ id: "b", label: "B" }] },
              ],
              links: [{ source: "a", target: "b", value: 10 }],
            },
          }),
        ),
      "pages[0].root.spec.stages[0].nodes[0].value",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "sankey",
              stages: [{ nodes: [{ id: "a", label: "A" }] }, { nodes: [{ id: "b", label: "B" }] }],
              links: [{ source: "a", target: "b", value: Number.POSITIVE_INFINITY }],
            },
          }),
        ),
      "pages[0].root.spec.links[0].value",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "sankey",
              stages: [{ nodes: [{ id: "a", label: "A" }] }, { nodes: [{ id: "b", label: "B" }] }],
              links: [{ source: "a", target: "b", value: 10 }],
              fillOpacity: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.fillOpacity",
    );

    // Unknown own properties (including disallowed `marks`) pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "sankey",
              stages: [
                { extraStage: 1, nodes: [{ id: "a", label: "A", extraNode: true }] },
                { nodes: [{ id: "b", label: "B" }] },
              ],
              links: [{ source: "a", target: "b", value: 10, extraLink: "x" }],
              marks: [],
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraStage":1');
      expect(unknownJson).toContain('"extraNode":true');
      expect(unknownJson).toContain('"extraLink":"x"');
      expect(unknownJson).toContain('"marks":[]');
    }

    // Focused normalizers enforce canonical Rust field order, sparse holes, and cycles.
    expect(
      Object.keys(normalizeSankeyNode({ value: 5, color: "ink", label: "A", id: "a" }, "node")),
    ).toEqual(["id", "label", "color", "value"]);
    expect(
      Object.keys(normalizeSankeyStage({ nodes: [{ id: "a", label: "A" }], label: "S0" }, "stage")),
    ).toEqual(["label", "nodes"]);
    expect(
      Object.keys(
        normalizeSankeyLink({ color: "ink", value: 5, target: "b", source: "a" }, "link"),
      ),
    ).toEqual(["source", "target", "value", "color"]);

    const sparseStages: unknown[] = [];
    sparseStages[1] = { nodes: [{ id: "b", label: "B" }] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeSankeySpec, undefined, [
          { stages: sparseStages, links: [{ source: "a", target: "b", value: 10 }] },
          "spec",
        ]),
      "spec.stages[0]",
    );

    const cyclicSankey: { type: "sankey"; stages: unknown[]; links: unknown[] } = {
      type: "sankey",
      stages: [],
      links: [],
    };
    cyclicSankey.stages.push(cyclicSankey);
    const skCycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicSankey, "spec"]),
      "spec.stages[0]",
    );
    expect(skCycleErr.message).toMatch(/cyclic reference/);
  });

  it("normalizes treemap and groupedTreemap f64 values, enforces f32 legendNcol, supports order-independent walking, preserves unknown keys, and rejects sparse/cycles", () => {
    const tmDoc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "treemap",
          items: [
            { label: "Big", value: 1e100, color: "ink" },
            { label: "Zero", value: -0 },
          ],
          legendNcol: -0,
        },
      },
    });
    const tmNorm = assertFiniteDocumentSpec(tmDoc);
    expect(JSON.parse(serializeDocumentSpec(tmDoc))).toEqual(tmNorm);
    const tmRoot = tmNorm.pages[0]?.root;
    if (
      tmRoot?.type === "box" &&
      tmRoot.child?.type === "chart" &&
      tmRoot.child.spec.type === "treemap"
    ) {
      expect(tmRoot.child.spec.items[0]?.value).toBe(1e100);
      expect(Object.is(tmRoot.child.spec.items[1]?.value, 0)).toBe(true);
      expect(Object.is(tmRoot.child.spec.legendNcol, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > treemap");
    }

    const gtmDoc = baseDoc({
      type: "chart",
      spec: {
        type: "groupedTreemap",
        groups: [
          {
            label: "Tech",
            color: "accent",
            items: [
              { label: "Cloud", value: 2e100 },
              { label: "AI", value: -0 },
            ],
          },
        ],
        legendNcol: -0,
      },
    });
    const gtmNorm = assertFiniteDocumentSpec(gtmDoc);
    expect(JSON.parse(serializeDocumentSpec(gtmDoc))).toEqual(gtmNorm);
    const gtmRoot = gtmNorm.pages[0]?.root;
    if (gtmRoot?.type === "chart" && gtmRoot.spec.type === "groupedTreemap") {
      expect(gtmRoot.spec.groups[0]?.items[0]?.value).toBe(2e100);
      expect(Object.is(gtmRoot.spec.groups[0]?.items[1]?.value, 0)).toBe(true);
      expect(Object.is(gtmRoot.spec.legendNcol, 0)).toBe(true);
    } else {
      expect.unreachable("expected chart > groupedTreemap");
    }

    // Order-independent `items` / `groups` before `type` still walk item values as f64.
    const itemsFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              items: [{ label: "A", value: 3e100 }],
              type: "treemap",
            },
          },
        },
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              groups: [{ label: "G", items: [{ label: "B", value: 4e100 }] }],
              type: "groupedTreemap",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [itemsFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("3e+100");
      expect(serialized).toContain("4e+100");
    }

    // Non-finite f64 item values & f32 overflow on legendNcol fail with exact astPaths.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "treemap",
              items: [{ label: "A", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.items[0].value",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedTreemap",
              groups: [{ label: "G", items: [{ label: "A", value: Number.POSITIVE_INFINITY }] }],
            },
          }),
        ),
      "pages[0].root.spec.groups[0].items[0].value",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "treemap",
              items: [{ label: "A", value: 10 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own keys (`marks`, `groups` on `treemap`, `items` on `groupedTreemap`, extras) pass
    // through `serializeDocumentSpec` verbatim for Rust `deny_unknown_fields`.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "treemap",
              items: [{ label: "A", value: 10, extraItem: true }],
              marks: [],
              groups: [],
            },
          },
        },
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "groupedTreemap",
              groups: [{ label: "G", items: [{ label: "A", value: 10 }], extraGroup: 7 }],
              items: [],
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraItem":true');
      expect(unknownJson).toContain('"marks":[]');
      expect(unknownJson).toContain('"groups":[]');
      expect(unknownJson).toContain('"extraGroup":7');
      expect(unknownJson).toContain('"items":[]');
    }

    // Focused normalizers enforce canonical Rust field order, sparse holes, and cycle guards.
    expect(
      Object.keys(normalizeTreemapItem({ color: "ink", value: 5, label: "A" }, "item")),
    ).toEqual(["label", "value", "color"]);
    expect(
      Object.keys(
        normalizeTreemapGroup({ color: "ink", items: [{ label: "A", value: 5 }], label: "G" }, "g"),
      ),
    ).toEqual(["label", "items", "color"]);

    const sparseItems: unknown[] = [];
    sparseItems[1] = { label: "B", value: 10 };
    expectInvalidValueAt(
      () => Reflect.apply(normalizeTreemapSpec, undefined, [{ items: sparseItems }, "spec"]),
      "spec.items[0]",
    );
    const sparseGroups: unknown[] = [];
    sparseGroups[1] = { label: "G", items: [{ label: "B", value: 10 }] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedTreemapSpec, undefined, [{ groups: sparseGroups }, "spec"]),
      "spec.groups[0]",
    );

    const cyclicTm: { type: "treemap"; items: unknown[] } = { type: "treemap", items: [] };
    cyclicTm.items.push(cyclicTm);
    expect(
      expectInvalidValueAt(
        () => Reflect.apply(normalizeChartSpec, undefined, [cyclicTm, "spec"]),
        "spec.items[0]",
      ).message,
    ).toMatch(/cyclic reference/);

    const cyclicGtm: { type: "groupedTreemap"; groups: unknown[] } = {
      type: "groupedTreemap",
      groups: [],
    };
    cyclicGtm.groups.push(cyclicGtm);
    expect(
      expectInvalidValueAt(
        () => Reflect.apply(normalizeChartSpec, undefined, [cyclicGtm, "spec"]),
        "spec.groups[0]",
      ).message,
    ).toMatch(/cyclic reference/);
  });

  it("preserves stackMode and normalizes categoryTickStep across all 6 vertical chart specs while passing unknown horizontal keys to Rust", () => {
    const verticalSpecs = [
      {
        type: "timelineBars",
        categories: ["Q1", "Q2"],
        values: [10, 20],
        categoryTickStep: -0,
      },
      {
        type: "stackedTimelineBars",
        categories: ["Q1", "Q2"],
        series: [{ name: "A", values: [10, 20] }],
        categoryTickStep: -0,
      },
      {
        type: "groupedBars",
        categories: ["Q1", "Q2"],
        series: [{ name: "A", values: [10, 20] }],
        categoryTickStep: -0,
      },
      {
        type: "multiScenarioLines",
        categories: ["Q1", "Q2"],
        series: [{ name: "Base", values: [10, 20] }],
        categoryTickStep: -0,
      },
      {
        type: "stackedArea",
        categories: ["Q1", "Q2"],
        series: [{ name: "Core", values: [10, 20] }],
        stackMode: "percent",
        categoryTickStep: -0,
      },
      {
        type: "varianceBridge",
        steps: [
          { label: "Start", kind: "total", value: 100 },
          { label: "End", kind: "total", value: 100 },
        ],
        categoryTickStep: -0,
      },
    ] as const;

    for (const spec of verticalSpecs) {
      const doc = baseDoc({ type: "chart", spec });
      const norm = assertFiniteDocumentSpec(doc);
      expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);
      const root = norm.pages[0]?.root;
      if (root?.type === "chart" && "categoryTickStep" in root.spec) {
        expect(root.spec.type).toBe(spec.type);
        expect(Object.is(root.spec.categoryTickStep, 0)).toBe(true);
        if (root.spec.type === "stackedArea") {
          expect(root.spec.stackMode).toBe("percent");
        }
      } else {
        expect.unreachable(`expected vertical chart with categoryTickStep for ${spec.type}`);
      }

      for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, 1e39]) {
        expectInvalidValueAt(
          () =>
            assertFiniteDocumentSpec(
              baseDoc({
                type: "chart",
                spec: { ...spec, categoryTickStep: bad },
              }),
            ),
          "pages[0].root.spec.categoryTickStep",
        );
      }
    }

    // Horizontal spec with unknown `categoryTickStep` passes through `serializeDocumentSpec`
    // verbatim for Rust `deny_unknown_fields`.
    const badHoriz = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A", "B"],
              values: [10, 20],
              categoryTickStep: 2,
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [badHoriz]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain('"categoryTickStep":2');
    }
  });

  it("preserves gapMode on multiScenarioLines while passing unknown gap_mode and lineOverlay.gapMode verbatim to Rust", () => {
    for (const gapMode of ["break", "connect"] as const) {
      const doc = baseDoc({
        type: "chart",
        spec: {
          type: "multiScenarioLines",
          categories: ["C0", "C1", "C2"],
          series: [{ name: "Base", values: [10, null, -0] }],
          gapMode,
        },
      });
      const norm = assertFiniteDocumentSpec(doc);
      expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);
      const root = norm.pages[0]?.root;
      if (root?.type === "chart" && root.spec.type === "multiScenarioLines") {
        expect(root.spec.gapMode).toBe(gapMode);
        expect(Object.is(root.spec.series[0]?.values[2], 0)).toBe(true);
      } else {
        expect.unreachable("expected multiScenarioLines chart");
      }
    }

    const omittedDoc = baseDoc({
      type: "chart",
      spec: {
        type: "multiScenarioLines",
        categories: ["C0", "C1", "C2"],
        series: [{ name: "Base", values: [10, null, 30] }],
      },
    });
    const omittedNorm = assertFiniteDocumentSpec(omittedDoc);
    const omittedRoot = assertChartNode(omittedNorm.pages[0]?.root, "omitted gapMode root");
    expect(Object.hasOwn(omittedRoot.spec, "gapMode")).toBe(false);

    // Unknown `gap_mode` and `lineOverlay.gapMode` pass through `serializeDocumentSpec` for Rust `deny_unknown_fields`.
    const rawUnknowns = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["C0", "C1", "C2"],
              series: [{ name: "Base", values: [10, null, 30] }],
              gap_mode: "connect",
              marks: [
                {
                  type: "lineOverlay",
                  values: [10, null, 20],
                  axis: { type: "primary" },
                  gapMode: "connect",
                },
              ],
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [rawUnknowns]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain('"gap_mode":"connect"');
      expect(serialized).toContain('"gapMode":"connect"');
    }
  });

  it("normalizes xyLines f64 points/xLim/yLim/marks, supports order-independent walking, preserves unknown keys, and rejects sparse/cycles", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "xyLines",
          series: [
            {
              name: "Vintage",
              points: [
                { x: -0, y: 1e100 },
                { x: 1e100, y: -0 },
              ],
              color: "accent",
              lineStyle: "dashed",
              marker: "diamond",
            },
          ],
          xLim: { min: -2e100, max: 2e100 },
          yLim: { min: -1e100, max: 3e100 },
          legendNcol: -0,
          marks: [
            { type: "referenceLine", axis: "x", value: -0, label: "Origin" },
            { type: "band", span: { type: "y", start: -1e100, end: 1e100 } },
            { type: "callout", x: 1e100, y: -0, text: "End" },
          ],
        },
      },
    });

    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);
    const root = norm.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "xyLines"
    ) {
      expect(Object.is(root.child.spec.series[0]?.points[0]?.x, 0)).toBe(true);
      expect(root.child.spec.series[0]?.points[0]?.y).toBe(1e100);
      expect(Object.is(root.child.spec.series[0]?.points[1]?.y, 0)).toBe(true);
      expect(Object.is(root.child.spec.legendNcol, 0)).toBe(true);
      const m0 = root.child.spec.marks?.[0];
      expect(Object.is(m0?.type === "referenceLine" ? m0.value : undefined, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > xyLines");
    }

    // Order-independent `series` before `type` still walks points as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "S", points: [{ x: 2e100, y: -3e100 }] }],
              xLim: { min: 0, max: 4e100 },
              type: "xyLines",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("2e+100");
      expect(serialized).toContain("-3e+100");
    }

    // Non-finite point x/y and f32 overflow on legendNcol fail with exact astPaths.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "xyLines",
              series: [{ name: "S", points: [{ x: Number.NaN, y: 1 }] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].points[0].x",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "xyLines",
              series: [{ name: "S", points: [{ x: 0, y: Number.POSITIVE_INFINITY }] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].points[0].y",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "xyLines",
              series: [{ name: "S", points: [{ x: 0, y: 1 }] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Focused normalizers enforce canonical Rust field order, sparse holes, and cycle guards.
    expect(Object.keys(normalizeXyLinePoint({ y: 2, x: -0 }, "pt"))).toEqual(["x", "y"]);
    expect(
      Object.keys(
        normalizeXyLineSeries(
          {
            marker: "square",
            lineStyle: "dotted",
            color: "ink",
            points: [{ x: 0, y: 1 }],
            name: "S",
          },
          "s",
        ),
      ),
    ).toEqual(["name", "points", "color", "lineStyle", "marker"]);

    const sparsePoints: unknown[] = [];
    sparsePoints[1] = { x: 1, y: 2 };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeXyLinesSpec, undefined, [
          { series: [{ name: "S", points: sparsePoints }] },
          "spec",
        ]),
      "spec.series[0].points[0]",
    );

    const cyclicXy: { type: "xyLines"; series: unknown[] } = { type: "xyLines", series: [] };
    cyclicXy.series.push(cyclicXy);
    expect(
      expectInvalidValueAt(
        () => Reflect.apply(normalizeChartSpec, undefined, [cyclicXy, "spec"]),
        "spec.series[0]",
      ).message,
    ).toMatch(/cyclic reference/);
  });

  it("normalizes editorial Tier 1a chrome, emphasis, markerPlacement, highlights, and bridge step color with cycle/sparse/unknown-key guards", () => {
    // normalizeBarHighlight canonical key order, -0 -> 0, sparse holes, f32 overflow, and cycle guard.
    const hl = normalizeBarHighlight(
      { label: "Shock", color: "accent", indices: [-0, 2] },
      "highlights[0]",
    );
    expect(Object.keys(hl)).toEqual(["indices", "color", "label"]);
    expect(Object.is(hl.indices[0], 0)).toBe(true);

    const sparseIdx: number[] = [];
    sparseIdx[1] = 2;
    expectInvalidValueAt(
      () => normalizeBarHighlight({ indices: sparseIdx, color: "accent" }, "highlights[0]"),
      "highlights[0].indices[0]",
    );
    expectInvalidValueAt(
      () => normalizeBarHighlight({ indices: [1e39], color: "accent" }, "highlights[0]"),
      "highlights[0].indices[0]",
    );
    const cyclicTb: {
      type: "timelineBars";
      categories: string[];
      values: number[];
      highlights: unknown[];
    } = {
      type: "timelineBars",
      categories: ["A"],
      values: [1],
      highlights: [],
    };
    cyclicTb.highlights.push(cyclicTb);
    expect(
      expectInvalidValueAt(
        () => Reflect.apply(normalizeChartSpec, undefined, [cyclicTb, "spec"]),
        "spec.highlights[0]",
      ).message,
    ).toMatch(/cyclic reference/);

    // Empty highlights array omitted in normalizeChartSpec.
    const tbOmit = normalizeChartSpec(
      {
        type: "timelineBars",
        categories: ["A"],
        values: [10],
        highlights: [],
        valueAxis: "hidden",
        tickUnits: "topOnly",
      },
      "spec",
    );
    expect(Object.hasOwn(tbOmit, "highlights")).toBe(false);
    expect(Object.keys(tbOmit)).toEqual(["type", "categories", "values", "valueAxis", "tickUnits"]);

    // normalizeVarianceBridgeStep canonical order with color.
    const step = normalizeVarianceBridgeStep(
      { color: "accent", value: -0, kind: "delta", label: "FX" },
      "steps[0]",
    );
    expect(Object.keys(step)).toEqual(["label", "kind", "value", "color"]);
    expect(Object.is(step.value, 0)).toBe(true);

    // Full DocumentSpec validation & serialization round-trip with Tier 1a fields across vertical, horizontal, and XY.
    const doc = baseDoc({
      type: "stack",
      children: [
        {
          node: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["FY22", "FY23"],
              values: [1e100, -0],
              highlights: [{ indices: [-0], color: "accent", label: "Lead" }],
              valueAxis: "hidden",
              gridlines: "hidden",
              axisSpine: "hidden",
              zeroBaseline: "visible",
              tickMarks: "visible",
              tickUnits: "topOnly",
              marks: [
                {
                  type: "lineOverlay",
                  values: [1e100, 2e100],
                  axis: { type: "primary" },
                  emphasis: "primary",
                  markerPlacement: "last",
                },
              ],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A"],
              values: [10],
              xAxisPosition: "top",
              tickMarks: "visible",
              tickUnits: "topOnly",
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "xyLines",
              series: [
                {
                  name: "Lead",
                  points: [{ x: -0, y: 1e100 }],
                  emphasis: "primary",
                  markerPlacement: "endpoints",
                },
              ],
              xAxis: "visible",
              yAxis: "hidden",
              gridlines: "horizontal",
              xSpine: "visible",
              ySpine: "hidden",
              zeroBaseline: "none",
              tickMarks: "x",
              xAxisPosition: "top",
              tickUnits: "topOnly",
            },
          },
        },
      ],
    });
    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);

    // Canonical normalizeChartSpec rejects xAxisPosition on vertical presets and chrome keys on non-Cartesian presets.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["A"], values: [1], xAxisPosition: "top" },
          "spec",
        ]),
      "spec.xAxisPosition",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "pie", slices: [{ label: "A", value: 1 }], gridlines: "hidden" },
          "spec",
        ]),
      "spec.gridlines",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          {
            type: "timelineBars",
            categories: ["A"],
            values: [1],
            highlights: [{ indices: [0], color: "accent", unknown: true }],
          },
          "spec",
        ]),
      "spec.highlights[0].unknown",
    );
  });

  it("preserves all Increment 2 (Tier 1b) fields without stripping, rejects sparse/invalid label arrays, and rejects valueLabels on stackedArea", () => {
    const doc = baseDoc({
      type: "stack",
      children: [
        {
          node: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["FY22\nAct", "FY23\nAct"],
              values: [1e100, -0],
              valueLabelPlacement: "insideEnd",
              valueLabels: ["$100M\nBase", null],
              marks: [
                {
                  type: "callout",
                  categoryIndex: 1,
                  value: -0,
                  text: "Note\nLine2",
                  style: "plain",
                  leaderStyle: "curved",
                  pointer: "anchor",
                },
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 1e100,
                  endValue: 2e100,
                  label: "+100%",
                  style: "plain",
                },
              ],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1", "Q2"],
              series: [{ name: "Core", values: [60, 70], valueLabels: ["60\n(60%)", null] }],
              totalLabels: ["60\nTot", null],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [
                { label: "Start", kind: "total", value: 100, valueLabel: "$100M" },
                {
                  label: "FX",
                  kind: "delta",
                  value: -10,
                  color: "accent",
                  valueLabel: "-10\n(FX)",
                },
              ],
              valueLabelPlacement: "insideCenter",
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "S", points: [{ x: 1, y: 2, label: "A\nB" }] }],
              marks: [
                {
                  type: "callout",
                  x: 1,
                  y: 2,
                  text: "Outlier\nPoint",
                  style: "plain",
                  leaderStyle: "curved",
                  pointer: "label",
                },
              ],
            },
          },
        },
      ],
    });
    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);

    // Direct chart mark normalizers preserve style / leaderStyle / pointer.
    expect(
      normalizeChartMark(
        {
          type: "callout",
          categoryIndex: 0,
          value: -0,
          text: "Hi",
          style: "plain",
          leaderStyle: "curved",
          pointer: "label",
        },
        "marks[0]",
      ),
    ).toEqual({
      type: "callout",
      categoryIndex: 0,
      value: 0,
      text: "Hi",
      style: "plain",
      leaderStyle: "curved",
      pointer: "label",
    });
    expect(
      normalizeXyChartMark(
        {
          type: "callout",
          x: -0,
          y: 1e100,
          text: "Hi",
          style: "plain",
          leaderStyle: "curved",
          pointer: "anchor",
        },
        "marks[0]",
      ),
    ).toEqual({
      type: "callout",
      x: 0,
      y: 1e100,
      text: "Hi",
      style: "plain",
      leaderStyle: "curved",
      pointer: "anchor",
    });
    expect(
      normalizeChartMark(
        {
          type: "growthArrow",
          startIndex: 0,
          endIndex: 1,
          startValue: 1,
          endValue: 2,
          label: "+100%",
          style: "plain",
        },
        "marks[0]",
      ),
    ).toEqual({
      type: "growthArrow",
      startIndex: 0,
      endIndex: 1,
      startValue: 1,
      endValue: 2,
      label: "+100%",
      style: "plain",
    });

    // Sparse holes & non-string/non-null elements rejected with exact astPath.
    const sparse: (string | null)[] = [];
    sparse[0] = "ok";
    sparse[2] = "after-hole";
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          {
            type: "timelineBars",
            categories: ["A", "B", "C"],
            values: [1, 2, 3],
            valueLabels: sparse,
          },
          "spec",
        ),
      "spec.valueLabels[1]",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          {
            type: "stackedHorizontalBars",
            categories: ["A", "B", "C"],
            series: [{ name: "S", values: [1, 2, 3] }],
            totalLabels: sparse,
          },
          "spec",
        ),
      "spec.totalLabels[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          {
            type: "groupedBars",
            categories: ["A"],
            series: [{ name: "S", values: [1], valueLabels: [42] }],
          },
          "spec",
        ]),
      "spec.series[0].valueLabels[0]",
    );

    // stackedArea rejects valueLabels on AreaSeriesSpec via normalizeStackedAreaSpec.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeStackedAreaSpec, undefined, [
          {
            categories: ["Q1", "Q2"],
            series: [{ name: "S", values: [1, 2], valueLabels: ["1", "2"] }],
          },
          "spec",
        ]),
      "spec.series[0].valueLabels",
    );
  });

  it("preserves all Increment 3 (Tier 2a) options in canonical Rust field order and rejects disallowed keys", () => {
    const doc = baseDoc({
      type: "stack",
      children: [
        {
          node: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["FY22", "FY23"],
              series: [{ name: "Core", values: [10, 20] }],
              endLabels: "nameAndValue",
              marks: [
                {
                  type: "lineOverlay",
                  values: [5, 15],
                  axis: { type: "primary" },
                  interpolation: "smooth",
                },
              ],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "footballField",
              style: "dumbbell",
              ranges: [{ label: "DCF", low: 20, high: 80, midpoint: 50 }],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "groupedTreemap",
              tiling: "columns",
              tilePercentBase: "group",
              showGroupTotals: true,
              groups: [{ label: "NA", items: [{ label: "Cloud", value: 10 }] }],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "bubble",
              sizeLegendLoc: "bottom",
              sizeLegendStyle: "nested",
              series: [{ name: "Peers", points: [{ x: 1, y: 2, size: 10 }] }],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              interpolation: "smooth",
              categories: ["Q1", "Q2", "Q3"],
              series: [{ name: "Base", values: [1, 3, 2] }],
            },
          },
        },
        {
          node: {
            type: "chart",
            spec: {
              type: "xyLines",
              interpolation: "smooth",
              series: [
                {
                  name: "Curve",
                  points: [
                    { x: 0, y: 1 },
                    { x: 5, y: 8 },
                    { x: 10, y: 2 },
                  ],
                },
              ],
            },
          },
        },
      ],
    });
    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);

    // Canonical key ordering on normalizeGroupedTreemapSpec & normalizeChartSpec.
    const gtm = normalizeGroupedTreemapSpec(
      {
        showGroupTotals: true,
        tilePercentBase: "group",
        tiling: "columns",
        sort: "none",
        groups: [{ label: "NA", items: [{ label: "A", value: 10 }] }],
      },
      "spec",
    );
    expect(Object.keys(gtm)).toEqual([
      "type",
      "groups",
      "tiling",
      "sort",
      "tilePercentBase",
      "showGroupTotals",
    ]);

    // Flat treemap rejects groupedTreemap-only keys; stackedArea rejects interpolation.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "treemap", items: [{ label: "A", value: 1 }], showGroupTotals: true },
          "spec",
        ]),
      "spec.showGroupTotals",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          {
            type: "stackedArea",
            categories: ["Q1", "Q2"],
            series: [{ name: "A", values: [1, 2] }],
            interpolation: "smooth",
          },
          "spec",
        ]),
      "spec.interpolation",
    );
  });

  it("preserves Increment 4 (Tier 2b) xScale and yScale on XY specs in canonical order and rejects disallowed keys", () => {
    const sc = normalizeScatterSpec(
      {
        yScale: "log10",
        xScale: "linear",
        yDomainMode: "autoFit",
        xDomainMode: "zeroAnchored",
        series: [{ name: "S", points: [{ x: 1, y: 10 }] }],
      },
      "spec",
    );
    expect(Object.keys(sc)).toEqual([
      "type",
      "series",
      "xDomainMode",
      "yDomainMode",
      "xScale",
      "yScale",
    ]);

    const bub = normalizeBubbleSpec(
      {
        yScale: "log10",
        xScale: "log10",
        series: [{ name: "B", points: [{ x: 1, y: 10, size: 5 }] }],
      },
      "spec",
    );
    expect(Object.keys(bub)).toEqual(["type", "series", "xScale", "yScale"]);

    const xl = normalizeXyLinesSpec(
      {
        interpolation: "smooth",
        yScale: "log10",
        xScale: "log10",
        series: [
          {
            name: "L",
            points: [
              { x: 1, y: 10 },
              { x: 10, y: 100 },
            ],
          },
        ],
      },
      "spec",
    );
    expect(Object.keys(xl)).toEqual(["type", "series", "xScale", "yScale", "interpolation"]);

    const doc = baseDoc({
      type: "stack",
      children: [
        { node: { type: "chart", spec: sc } },
        { node: { type: "chart", spec: bub } },
        { node: { type: "chart", spec: xl } },
      ],
    });
    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);

    // Reject xScale/yScale on non-XY presets and snake_case on XY presets.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["Q1"], values: [10], yScale: "log10" },
          "spec",
        ]),
      "spec.yScale",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          {
            type: "multiScenarioLines",
            categories: ["Q1", "Q2"],
            series: [{ name: "A", values: [1, 2] }],
            xScale: "log10",
          },
          "spec",
        ]),
      "spec.xScale",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          {
            type: "scatter",
            series: [{ name: "S", points: [{ x: 1, y: 2 }] }],
            x_scale: "log10",
          },
          "spec",
        ]),
      "spec.x_scale",
    );
  });

  it("normalizes style?: BarStyle on timelineBars and horizontalBars in canonical order and rejects disallowed keys", () => {
    const tb = normalizeTimelineBarsSpec(
      {
        forecastStart: 1,
        style: "lollipop",
        categories: ["FY24", "FY25E"],
        values: [100, -0],
      },
      "spec",
    );
    expect(Object.keys(tb)).toEqual(["type", "categories", "values", "style", "forecastStart"]);
    expect(tb.style).toBe("lollipop");
    expect(Object.is(tb.values[1], 0)).toBe(true);

    const tbDefault = normalizeTimelineBarsSpec({ categories: ["FY24"], values: [50] }, "spec");
    expect("style" in tbDefault).toBe(false);

    const hb = normalizeHorizontalBarsSpec(
      {
        colorMode: "bySign",
        style: "lollipop",
        categories: ["North", "South"],
        values: [25, -15],
      },
      "spec",
    );
    expect(Object.keys(hb)).toEqual(["type", "categories", "values", "style", "colorMode"]);
    expect(hb.style).toBe("lollipop");

    const hbDefault = normalizeHorizontalBarsSpec({ categories: ["North"], values: [25] }, "spec");
    expect("style" in hbDefault).toBe(false);

    const doc = baseDoc({
      type: "stack",
      children: [{ node: { type: "chart", spec: tb } }, { node: { type: "chart", spec: hb } }],
    });
    const norm = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(norm);

    // Reject unknown keys on timelineBars / horizontalBars and `style` on out-of-scope bar presets.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["Q1"], values: [10], barStyle: "lollipop" },
          "spec",
        ]),
      "spec.barStyle",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "horizontalBars", categories: ["A"], values: [10], stemWidth: 2 },
          "spec",
        ]),
      "spec.stemWidth",
    );
    for (const badSpec of [
      {
        type: "groupedBars",
        categories: ["Q1"],
        series: [{ name: "A", values: [10] }],
        style: "lollipop",
      },
      {
        type: "stackedTimelineBars",
        categories: ["Q1"],
        series: [{ name: "A", values: [10] }],
        style: "lollipop",
      },
      {
        type: "groupedHorizontalBars",
        categories: ["A"],
        series: [{ name: "S", values: [10] }],
        style: "lollipop",
      },
      {
        type: "stackedHorizontalBars",
        categories: ["A"],
        series: [{ name: "S", values: [10] }],
        style: "lollipop",
      },
      {
        type: "varianceBridge",
        steps: [{ label: "Start", kind: "total", value: 10 }],
        style: "lollipop",
      },
    ]) {
      expectInvalidValueAt(
        () => Reflect.apply(normalizeChartSpec, undefined, [badSpec, "spec"]),
        "spec.style",
      );
    }
  });

  it("rejects sparse holes, explicit undefined, and non-string entries in categories arrays with exact index astPath", () => {
    const sparseCategories: unknown[] = [];
    sparseCategories.length = 3;
    sparseCategories[0] = "Q1";
    sparseCategories[2] = "Q3";

    const sparseErr = expectInvalidValueAt(
      () =>
        Reflect.apply(timelineBars, undefined, [
          { categories: sparseCategories, values: [10, 20, 30] },
        ]),
      "categories[1]",
    );
    expect(sparseErr.message).toContain("sparse array holes are not allowed");

    const undefErr = expectInvalidValueAt(
      () =>
        Reflect.apply(timelineBars, undefined, [
          { categories: ["Q1", undefined, "Q3"], values: [10, 20, 30] },
        ]),
      "categories[1]",
    );
    expect(undefErr.message).toContain("undefined array elements are not allowed");

    const nonStringErr = expectInvalidValueAt(
      () =>
        Reflect.apply(timelineBars, undefined, [
          { categories: ["Q1", 42, "Q3"], values: [10, 20, 30] },
        ]),
      "categories[1]",
    );
    expect(nonStringErr.message).toContain("expected string");

    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: sparseCategories, values: [10, 20, 30] },
          "spec",
        ]),
      "spec.categories[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["Q1", undefined, "Q3"], values: [10, 20, 30] },
          "spec",
        ]),
      "spec.categories[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["Q1", null, "Q3"], values: [10, 20, 30] },
          "spec",
        ]),
      "spec.categories[1]",
    );

    // Raw DocumentSpec chart series with `undefined` rejects with exact astPath, while `null` data gaps remain accepted.
    const rawUndefSeriesDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["Q1", "Q2", "Q3"],
              series: [{ name: "Base", values: [10, undefined, 30] }],
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [rawUndefSeriesDoc]),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [rawUndefSeriesDoc]),
      "pages[0].root.spec.series[0].values[1]",
    );

    const rawNullGapDoc = baseDoc({
      type: "chart",
      spec: {
        type: "multiScenarioLines",
        categories: ["Q1", "Q2", "Q3"],
        series: [{ name: "Base", values: [10, null, 30] }],
      },
    });
    expect(serializeDocumentSpec(rawNullGapDoc)).toContain('"values":[10,null,30]');
  });
});
