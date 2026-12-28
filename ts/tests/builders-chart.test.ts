import { describe, expect, expectTypeOf, it } from "vitest";

import {
  areaSeries,
  barHighlight,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bubble,
  bubbleSeries,
  callout,
  categoryBand,
  categoryLine,
  chart,
  donut,
  exhibit,
  footballField,
  footballFieldRange,
  groupedBars,
  groupedHorizontalBars,
  groupedTreemap,
  growthArrow,
  horizontalBars,
  lineOverlay,
  lineSeries,
  multiScenarioLines,
  pie,
  pieSlice,
  pointMarker,
  referenceLine,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  scatter,
  scatterSeries,
  stackedArea,
  stackedHorizontalBars,
  stackedTimelineBars,
  text,
  timelineBars,
  treemap,
  treemapGroup,
  treemapItem,
  valueBand,
  varianceBridge,
  xBand,
  xReferenceLine,
  xyCallout,
  xyLineSeries,
  xyLines,
  xyPointMarker,
  yBand,
  yReferenceLine,
} from "../src/index.js";
import type {
  AreaSeriesOptions,
  AreaSeriesSpec,
  BandMarkSpec,
  BandOptions,
  BandSpanSpec,
  BarColorMode,
  BarHighlightOptions,
  BarHighlightSpec,
  BarSeriesOptions,
  BarSeriesSpec,
  BarStyle,
  BoxSpec,
  BoxWrapperOptions,
  BridgeStepKind,
  BridgeStepOptions,
  BubbleOptions,
  BubblePointSpec,
  BubbleSeriesOptions,
  BubbleSeriesSpec,
  BubbleSizeLegendLoc,
  BubbleSpec,
  CalloutLeaderStyle,
  CalloutPointer,
  CalloutStyle,
  CartesianChromeOptions,
  CategoryBandSpanSpec,
  CategoryLineMarkSpec,
  CategoryLineOptions,
  CategoryLinePosition,
  ChartBoxOptions,
  ChartLeafOptions,
  ChartMarkSpec,
  ChartNodeSpec,
  ChartOptions,
  ChartSpec,
  ChartVisibility,
  DonutOptions,
  DonutSpec,
  ExhibitBoxOptions,
  ExhibitOptions,
  ExhibitStackOptions,
  FootballFieldColorMode,
  FootballFieldOptions,
  FootballFieldRangeOptions,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GroupedBarsOptions,
  GroupedBarsSpec,
  GroupedHorizontalBarsOptions,
  GroupedHorizontalBarsSpec,
  GroupedTreemapOptions,
  GroupedTreemapSpec,
  GrowthArrowMarkSpec,
  GrowthArrowOptions,
  GrowthArrowStyle,
  HorizontalBarsOptions,
  HorizontalBarsSpec,
  HorizontalCartesianChromeOptions,
  ImageBoxOptions,
  LineGapMode,
  LineOverlayAxisInput,
  LineOverlayAxisSpec,
  LineOverlayMarkSpec,
  LineOverlayOptions,
  MarkLabelPlacement,
  MarkerPlacement,
  NumericScaleKind,
  PieLegendLoc,
  PieOptions,
  PieSliceOptions,
  PieSliceSpec,
  PieSpec,
  PointMarkerMarkSpec,
  PointMarkerOptions,
  PrimaryLineOverlayAxisSpec,
  ReferenceLineMarkSpec,
  ReferenceLineOptions,
  SankeyLinkColorMode,
  SankeyLinkOptions,
  SankeyLinkSpec,
  SankeyNodeLabelMode,
  SankeyNodeOptions,
  SankeyNodeSpec,
  SankeyOptions,
  SankeySpec,
  SankeyStageOptions,
  SankeyStageSpec,
  ScatterOptions,
  ScatterPointSpec,
  ScatterSeriesOptions,
  ScatterSeriesSpec,
  ScatterSpec,
  SecondaryLineOverlayAxisInput,
  SecondaryLineOverlayAxisSpec,
  SegmentLabelMode,
  SeriesEmphasis,
  SliceLabelMode,
  SliceLabelPlacement,
  StackedAreaOptions,
  StackedAreaSpec,
  StackedHorizontalBarsOptions,
  StackedHorizontalBarsSpec,
  StackedTimelineBarsOptions,
  StackedTimelineBarsSpec,
  StackMode,
  StackSpec,
  TickUnitMode,
  TreemapGroupOptions,
  TreemapGroupSpec,
  TreemapItemOptions,
  TreemapItemSpec,
  TreemapLabelMode,
  TreemapLegendLoc,
  TreemapOptions,
  TreemapSort,
  TreemapSpec,
  ValueBandSpanSpec,
  ValueLabelPlacement,
  VarianceBridgeOptions,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
  XAxisPosition,
  XBandSpanSpec,
  XyAxis,
  XyBandMarkSpec,
  XyBandSpanSpec,
  XyCalloutMarkSpec,
  XyCalloutOptions,
  XyChartMarkSpec,
  XyChromeOptions,
  XyGridlinesMode,
  XyPointMarkerMarkSpec,
  XyPointMarkerOptions,
  XyReferenceLineMarkSpec,
  XyTickMarksMode,
  XyZeroBaselineMode,
  YBandSpanSpec,
} from "../src/index.js";
import {
  assertNoUndefinedOwnProperties,
  expectF10Error,
  expectInvalidValueAt,
  invoke,
} from "./helpers/assertions.js";

function forwardChart(spec: ChartSpec, options?: ChartOptions) {
  return chart(spec, options);
}

function forwardExhibit(options: ExhibitOptions) {
  return exhibit(options);
}

describe("S22 Scenario 1: Canonical chart preset, mark, and chart() builders", () => {
  it("constructs timelineBars, multiScenarioLines, lineSeries, referenceLine, callout, and chart() matching canonical JSON 1:1", () => {
    const includeOptional = false;
    const rawCategories = ["FY22", "FY23", "FY24E", "FY25E"];
    const rawValues = [120, -0, 1e100, 185];

    const barsSpec = timelineBars({
      categories: rawCategories,
      values: rawValues,
      forecastStart: 2,
      actualColor: "accent",
      forecastColor: "#93c5fd",
      actualLabel: "Actual",
      forecastLabel: "Estimate",
      axisLabel: "USD M",
      valueFmt: "${:,.0f}M",
      yLim: [-0, 2e100],
      showValues: true,
      legendLoc: "top",
      legendNcol: 2,
      marks: [
        includeOptional && referenceLine(50),
        referenceLine(-0, { label: "Floor", color: "ink", lineStyle: "dashed" }),
        null,
        callout({ categoryIndex: 3, value: 185, text: "Peak", color: "accent" }),
        undefined,
      ],
    });

    // Mutating caller arrays after construction must not affect returned spec.
    rawCategories.push("FY26E");
    rawValues.push(999);

    assertNoUndefinedOwnProperties(barsSpec);
    expect(barsSpec).toEqual({
      type: "timelineBars",
      categories: ["FY22", "FY23", "FY24E", "FY25E"],
      values: [120, 0, 1e100, 185],
      forecastStart: 2,
      actualColor: "accent",
      forecastColor: "#93c5fd",
      actualLabel: "Actual",
      forecastLabel: "Estimate",
      axisLabel: "USD M",
      valueFmt: "${:,.0f}M",
      yLim: { min: 0, max: 2e100 },
      showValues: true,
      legendLoc: "top",
      legendNcol: 2,
      marks: [
        { type: "referenceLine", value: 0, label: "Floor", color: "ink", lineStyle: "dashed" },
        { type: "callout", categoryIndex: 3, value: 185, text: "Peak", color: "accent" },
      ],
    });
    expect(Object.is(barsSpec.values[1], 0)).toBe(true);
    expect(Object.is(barsSpec.yLim?.min, 0)).toBe(true);
    const firstMark = barsSpec.marks?.[0];
    expect(Object.is(firstMark?.type === "referenceLine" ? firstMark.value : undefined, 0)).toBe(
      true,
    );

    // Empty / all-falsy marks are omitted cleanly.
    const emptyMarksBars = timelineBars({
      categories: ["A"],
      values: [1],
      marks: [false, null, undefined],
    });
    expect(Object.hasOwn(emptyMarksBars, "marks")).toBe(false);
    const explicitEmptyMarks = timelineBars({ categories: ["A"], values: [1], marks: [] });
    expect(Object.hasOwn(explicitEmptyMarks, "marks")).toBe(false);

    // multiScenarioLines with sparse nulls, Maybe series/marks, yLim object, and -0 normalization
    const rawLineVals: (number | null)[] = [10, null, -0, 1e100];
    const baseSeries = lineSeries("Base", rawLineVals, {
      color: "accent",
      lineStyle: "solid",
      marker: "circle",
    });
    rawLineVals.push(999);
    expect(baseSeries.values).toEqual([10, null, 0, 1e100]);
    expect(Object.is(baseSeries.values[2], 0)).toBe(true);

    const linesSpec = multiScenarioLines({
      categories: ["Q1", "Q2", "Q3", "Q4"],
      series: [
        baseSeries,
        includeOptional && lineSeries("Ignored", [1, 2, 3, 4]),
        lineSeries("Upside", [null, 15, 22, 30], { lineStyle: "dashed", marker: "auto" }),
        null,
        undefined,
      ],
      forecastStart: 2,
      axisLabel: "Margin %",
      valueFmt: "{:.1f}%",
      yLim: { min: -0, max: 1.2e100 },
      domainMode: "autoFit",
      endLabels: "nameAndValue",
      legendLoc: "none",
      legendNcol: 1,
      marks: [referenceLine(1e100), false],
    });
    assertNoUndefinedOwnProperties(linesSpec);
    expect(linesSpec).toEqual({
      type: "multiScenarioLines",
      categories: ["Q1", "Q2", "Q3", "Q4"],
      series: [
        {
          name: "Base",
          values: [10, null, 0, 1e100],
          color: "accent",
          lineStyle: "solid",
          marker: "circle",
        },
        {
          name: "Upside",
          values: [null, 15, 22, 30],
          lineStyle: "dashed",
          marker: "auto",
        },
      ],
      forecastStart: 2,
      axisLabel: "Margin %",
      valueFmt: "{:.1f}%",
      yLim: { min: 0, max: 1.2e100 },
      domainMode: "autoFit",
      endLabels: "nameAndValue",
      legendLoc: "none",
      legendNcol: 1,
      marks: [{ type: "referenceLine", value: 1e100 }],
    });

    const linesNoMarks = multiScenarioLines({
      categories: ["Q1"],
      series: [lineSeries("Only", [1])],
      marks: [],
    });
    expect(Object.hasOwn(linesNoMarks, "marks")).toBe(false);

    // chart(...) bare leaf vs BoxSpec wrapper with hoisted label and explicit clip
    const bareChart = chart(barsSpec);
    const labeledChart = chart(barsSpec, { label: "rev-bars" });
    const boxedChart = chart(barsSpec, { height: 220, radius: 6, label: "rev-card" });
    const clippedChart = chart(barsSpec, { height: 220, radius: 6, clip: true, fill: "surface" });

    assertNoUndefinedOwnProperties(bareChart);
    assertNoUndefinedOwnProperties(labeledChart);
    assertNoUndefinedOwnProperties(boxedChart);
    assertNoUndefinedOwnProperties(clippedChart);

    expect(bareChart).toEqual({ type: "chart", spec: barsSpec });
    expect(bareChart.spec).not.toBe(barsSpec);
    expect(labeledChart).toEqual({ type: "chart", spec: barsSpec, label: "rev-bars" });
    expect(boxedChart).toEqual({
      type: "box",
      height: 220,
      radius: 6,
      label: "rev-card",
      child: { type: "chart", spec: barsSpec },
    });
    expect(Object.hasOwn(boxedChart, "clip")).toBe(false);
    if (boxedChart.type === "box" && boxedChart.child?.type === "chart") {
      expect(Object.hasOwn(boxedChart.child, "label")).toBe(false);
    }
    expect(clippedChart).toEqual({
      type: "box",
      height: 220,
      fill: { type: "solid", color: "surface" },
      radius: 6,
      clip: true,
      child: { type: "chart", spec: barsSpec },
    });

    // Type-level overload soundness & shared BoxWrapperOptions aliases
    const typedChartOpts: ChartOptions = { height: 180, label: "typed" };
    const fromTypedChart = chart(barsSpec, typedChartOpts);
    const forwardedChart = forwardChart(barsSpec, { width: 320 });

    expectTypeOf(bareChart).toEqualTypeOf<ChartNodeSpec>();
    expectTypeOf(labeledChart).toEqualTypeOf<ChartNodeSpec>();
    expectTypeOf(fromTypedChart).toEqualTypeOf<ChartNodeSpec | BoxSpec>();
    expectTypeOf(forwardChart).returns.toEqualTypeOf<ChartNodeSpec | BoxSpec>();
    expectTypeOf<ChartOptions>().not.toMatchTypeOf<ChartLeafOptions>();
    expectTypeOf<ImageBoxOptions>().toEqualTypeOf<BoxWrapperOptions>();
    expectTypeOf<ChartBoxOptions>().toEqualTypeOf<BoxWrapperOptions>();
    expectTypeOf<ExhibitBoxOptions>().toEqualTypeOf<BoxWrapperOptions>();

    expect(fromTypedChart.type).toBe("box");
    expect(forwardedChart.type).toBe("box");
  });

  it("rejects non-finite f64/f32 values, invalid tags, and cycles eagerly in chart builders with relative astPaths", () => {
    expect(expectF10Error(() => referenceLine(Number.NaN), "INVALID_VALUE").astPath).toBe("value");
    expect(
      expectF10Error(() => referenceLine(Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => callout({ categoryIndex: 1e39, value: 10, text: "x" }), "INVALID_VALUE")
        .astPath,
    ).toBe("categoryIndex");
    expect(
      expectF10Error(
        () => callout({ categoryIndex: 0, value: Number.NEGATIVE_INFINITY, text: "x" }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("value");
    expect(expectF10Error(() => lineSeries("S", [1, Number.NaN]), "INVALID_VALUE").astPath).toBe(
      "values[1]",
    );
    expect(
      expectF10Error(
        () => timelineBars({ categories: ["A"], values: [Number.NaN] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[0]");
    expect(
      expectF10Error(
        () => timelineBars({ categories: ["A"], values: [1], forecastStart: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("forecastStart");
    expect(
      expectF10Error(
        () => timelineBars({ categories: ["A"], values: [1], legendNcol: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () => timelineBars({ categories: ["A"], values: [1], yLim: [0, Number.POSITIVE_INFINITY] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("yLim.max");
    expect(
      expectF10Error(
        () =>
          multiScenarioLines({
            categories: ["A"],
            series: [{ name: "S", values: [Number.NEGATIVE_INFINITY] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");
    expect(
      expectF10Error(
        () => Reflect.apply(chart, undefined, [{ type: "unknownChart" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.type");
    expect(
      expectF10Error(
        () =>
          chart({
            type: "timelineBars",
            categories: ["A"],
            values: [Number.NaN],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.values[0]");

    // chart() accepts strictly canonical ChartSpec and rejects tuple yLim shorthand.
    expect(
      expectF10Error(
        () =>
          Reflect.apply(chart, undefined, [
            { type: "timelineBars", categories: ["A"], values: [1], yLim: [0, 10] },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.yLim");

    // Genuine self-referential cycles fail eagerly in chart() with cyclic reference message.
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
    const cycleErr = expectF10Error(
      () => Reflect.apply(chart, undefined, [cyclicLines]),
      "INVALID_VALUE",
    );
    expect(cycleErr.astPath).toBe("spec.series[0]");
    expect(cycleErr.message).toMatch(/cyclic reference/);

    // Sparse-array holes fail fast in chart builders instead of coercing to null.
    const sparseValues: number[] = [];
    sparseValues[0] = 10;
    sparseValues[2] = 30;
    expect(
      expectF10Error(
        () => timelineBars({ categories: ["A", "B", "C"], values: sparseValues }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[1]");
    expect(expectF10Error(() => lineSeries("S", sparseValues), "INVALID_VALUE").astPath).toBe(
      "values[1]",
    );
  });
});

describe("S22 Scenario 2: exhibit() composition helper", () => {
  it("lowers title, subtitle, body, source, gap, headerGap, bodySize, label, and box wrapper options cleanly", () => {
    const titleNode = text("body", "Revenue growth");
    const subtitleNode = text("body", "USD millions, FY22–FY25E");
    const bodyNode = chart(timelineBars({ categories: ["FY22", "FY23"], values: [100, 140] }), {
      label: "rev-chart",
    });
    const sourceNode = text("body", "Source: Company filings");

    // 1. Minimal exhibit: align="stretch", omitted gap, body in flex(1)
    const minimal = exhibit({ body: bodyNode });
    assertNoUndefinedOwnProperties(minimal);
    expect(minimal).toEqual({
      type: "stack",
      align: "stretch",
      children: [{ size: { type: "flex", weight: 1 }, node: bodyNode }],
    });
    expect(Object.hasOwn(minimal, "gap")).toBe(false);
    expect(Object.hasOwn(minimal, "label")).toBe(false);

    // 2. Full exhibit with headerGap grouping [title, subtitle] in inner align="stretch" stack
    const full = exhibit({
      title: titleNode,
      subtitle: subtitleNode,
      body: bodyNode,
      source: sourceNode,
      gap: 8,
      headerGap: 2,
      label: "exhibit-1",
    });
    assertNoUndefinedOwnProperties(full);
    expect(full).toEqual({
      type: "stack",
      gap: 8,
      align: "stretch",
      label: "exhibit-1",
      children: [
        {
          size: { type: "auto" },
          node: {
            type: "stack",
            gap: 2,
            align: "stretch",
            children: [
              { size: { type: "auto" }, node: titleNode },
              { size: { type: "auto" }, node: subtitleNode },
            ],
          },
        },
        { size: { type: "flex", weight: 1 }, node: bodyNode },
        { size: { type: "auto" }, node: sourceNode },
      ],
    });

    // headerGap: -0 still groups when both title and subtitle are present and normalizes -0 -> +0.
    const zeroHeaderGap = exhibit({
      title: titleNode,
      subtitle: subtitleNode,
      body: bodyNode,
      headerGap: -0,
    });
    expect(zeroHeaderGap.children[0]?.node.type).toBe("stack");
    if (zeroHeaderGap.children[0]?.node.type === "stack") {
      expect(Object.is(zeroHeaderGap.children[0].node.gap, 0)).toBe(true);
    }

    // 3. Both title and subtitle without headerGap -> placed directly in outer stack (no inner header stack)
    const flatHeader = exhibit({
      title: titleNode,
      subtitle: subtitleNode,
      body: bodyNode,
      gap: 6,
    });
    expect(flatHeader.children).toEqual([
      { size: { type: "auto" }, node: titleNode },
      { size: { type: "auto" }, node: subtitleNode },
      { size: { type: "flex", weight: 1 }, node: bodyNode },
    ]);

    // 4. headerGap with only one of title/subtitle (other falsy) -> direct child, no inner stack
    const titleOnlyWithHeaderGap = exhibit({
      title: titleNode,
      subtitle: false,
      body: bodyNode,
      source: null,
      headerGap: 2,
    });
    expect(titleOnlyWithHeaderGap.children).toEqual([
      { size: { type: "auto" }, node: titleNode },
      { size: { type: "flex", weight: 1 }, node: bodyNode },
    ]);

    const subtitleOnlyWithHeaderGap = exhibit({
      title: undefined,
      subtitle: subtitleNode,
      body: bodyNode,
      headerGap: 4,
    });
    expect(subtitleOnlyWithHeaderGap.children).toEqual([
      { size: { type: "auto" }, node: subtitleNode },
      { size: { type: "flex", weight: 1 }, node: bodyNode },
    ]);

    // 5. Custom bodySize overrides default flex(1)
    const autoBody = exhibit({ body: bodyNode, bodySize: { type: "auto" } });
    expect(autoBody.children).toEqual([{ size: { type: "auto" }, node: bodyNode }]);

    const weightedBody = exhibit({ body: bodyNode, bodySize: { type: "flex", weight: 2.5 } });
    expect(weightedBody.children).toEqual([
      { size: { type: "flex", weight: 2.5 }, node: bodyNode },
    ]);

    // 6. Box wrapper options wrap StackSpec in BoxSpec with hoisted label, explicit clip, and default align="stretch"
    const boxedExhibit = exhibit({
      title: titleNode,
      body: bodyNode,
      source: sourceNode,
      gap: 6,
      padding: 12,
      fill: "surface",
      radius: 6,
      label: "exhibit-card",
    });
    assertNoUndefinedOwnProperties(boxedExhibit);
    expect(boxedExhibit).toEqual({
      type: "box",
      padding: { top: 12, right: 12, bottom: 12, left: 12 },
      fill: { type: "solid", color: "surface" },
      radius: 6,
      align: "stretch",
      label: "exhibit-card",
      child: {
        type: "stack",
        gap: 6,
        align: "stretch",
        children: [
          { size: { type: "auto" }, node: titleNode },
          { size: { type: "flex", weight: 1 }, node: bodyNode },
          { size: { type: "auto" }, node: sourceNode },
        ],
      },
    });
    expect(Object.hasOwn(boxedExhibit, "clip")).toBe(false);
    expect(Object.hasOwn(boxedExhibit, "valign")).toBe(false);
    if (boxedExhibit.type === "box" && boxedExhibit.child?.type === "stack") {
      expect(Object.hasOwn(boxedExhibit.child, "label")).toBe(false);
    }

    const customAlignExhibit = exhibit({
      body: bodyNode,
      padding: 8,
      align: "center",
    });
    expect(customAlignExhibit.type).toBe("box");
    if (customAlignExhibit.type === "box") {
      expect(customAlignExhibit.align).toBe("center");
    }

    const clippedExhibit = exhibit({ body: bodyNode, radius: 6, clip: true });
    expect(clippedExhibit.type).toBe("box");
    if (clippedExhibit.type === "box") {
      expect(clippedExhibit.clip).toBe(true);
      expect(clippedExhibit.align).toBe("stretch");
    }

    // Type-level overload soundness
    const typedExhibitOpts: ExhibitOptions = { body: bodyNode, height: 240 };
    const fromTypedExhibit = exhibit(typedExhibitOpts);
    const forwarded = forwardExhibit({ body: bodyNode, padding: 8 });
    expectTypeOf(minimal).toEqualTypeOf<StackSpec>();
    expectTypeOf(full).toEqualTypeOf<StackSpec>();
    expectTypeOf(fromTypedExhibit).toEqualTypeOf<StackSpec | BoxSpec>();
    expectTypeOf(forwardExhibit).returns.toEqualTypeOf<StackSpec | BoxSpec>();
    expectTypeOf<ExhibitOptions>().not.toMatchTypeOf<ExhibitStackOptions>();
    expect(fromTypedExhibit.type).toBe("box");
    expect(forwarded.type).toBe("box");
  });

  it("rejects non-finite gap, headerGap (even when title/subtitle absent), bodySize, and box options with INVALID_VALUE", () => {
    const bodyNode = box();

    expect(
      expectF10Error(() => exhibit({ body: bodyNode, gap: Number.NaN }), "INVALID_VALUE").astPath,
    ).toBe("gap");
    expect(
      expectF10Error(() => exhibit({ body: bodyNode, gap: 1e39 }), "INVALID_VALUE").astPath,
    ).toBe("gap");
    expect(
      expectF10Error(
        () => exhibit({ body: bodyNode, headerGap: Number.POSITIVE_INFINITY }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("headerGap");
    expect(
      expectF10Error(
        () => exhibit({ body: bodyNode, bodySize: { type: "flex", weight: Number.NaN } }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("bodySize.weight");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(exhibit, undefined, [
            { body: bodyNode, bodySize: { type: "pt", value: 10 } },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("bodySize.type");
    expect(
      expectF10Error(() => exhibit({ body: bodyNode, height: Number.NaN }), "INVALID_VALUE")
        .astPath,
    ).toBe("height");
  });

  it("builds canonical barSeries and stackedTimelineBars with tuple yLim, Maybe compaction, empty marks omission, and f64 validation", () => {
    const core = barSeries("Core", [40, -0, 1e100], { color: "accent" });
    const cloud = barSeries("Cloud", [20, 30, 5e99]);
    assertNoUndefinedOwnProperties(core);
    assertNoUndefinedOwnProperties(cloud);
    expect(core).toEqual({ name: "Core", values: [40, 0, 1e100], color: "accent" });
    expect(Object.is(core.values[1], 0)).toBe(true);
    expect(cloud).toEqual({ name: "Cloud", values: [20, 30, 5e99] });
    expect(Object.hasOwn(cloud, "color")).toBe(false);

    const spec = stackedTimelineBars({
      categories: ["FY22", "FY23", "FY24E"],
      series: [core, false, null, undefined, cloud],
      forecastStart: 2,
      axisLabel: "Revenue",
      valueFmt: "${:.0f}M",
      yLim: [-0, 2e100],
      showTotals: false,
      segmentLabels: "fit",
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [null, referenceLine(1.5e100, { label: "Cap" }), false, undefined],
    });
    assertNoUndefinedOwnProperties(spec);
    expect(spec).toEqual({
      type: "stackedTimelineBars",
      categories: ["FY22", "FY23", "FY24E"],
      series: [
        { name: "Core", values: [40, 0, 1e100], color: "accent" },
        { name: "Cloud", values: [20, 30, 5e99] },
      ],
      forecastStart: 2,
      axisLabel: "Revenue",
      valueFmt: "${:.0f}M",
      yLim: { min: 0, max: 2e100 },
      showTotals: false,
      segmentLabels: "fit",
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [{ type: "referenceLine", value: 1.5e100, label: "Cap" }],
    });
    expect(Object.is(spec.yLim?.min, 0)).toBe(true);

    // Empty or all-falsy marks are omitted from canonical JSON.
    const emptyMarks = stackedTimelineBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      marks: [],
    });
    expect(Object.hasOwn(emptyMarks, "marks")).toBe(false);
    const falsyMarks = stackedTimelineBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      marks: [false, null, undefined],
    });
    expect(Object.hasOwn(falsyMarks, "marks")).toBe(false);

    // NaN, ±Infinity, sparse holes, and null in barSeries throw F10Error("INVALID_VALUE") with exact astPath.
    expect(expectF10Error(() => barSeries("A", [1, Number.NaN]), "INVALID_VALUE").astPath).toBe(
      "values[1]",
    );
    expect(
      expectF10Error(() => barSeries("A", [Number.POSITIVE_INFINITY]), "INVALID_VALUE").astPath,
    ).toBe("values[0]");
    expect(
      expectF10Error(() => barSeries("A", [1, 2, Number.NEGATIVE_INFINITY]), "INVALID_VALUE")
        .astPath,
    ).toBe("values[2]");
    const sparse: number[] = [];
    sparse[0] = 1;
    sparse[2] = 3;
    expect(expectF10Error(() => barSeries("A", sparse), "INVALID_VALUE").astPath).toBe("values[1]");
    expect(
      expectF10Error(() => Reflect.apply(barSeries, undefined, ["A", [1, null]]), "INVALID_VALUE")
        .astPath,
    ).toBe("values[1]");

    // Integer metadata stays f32-checked; nested series values report exact astPath.
    expect(
      expectF10Error(
        () =>
          stackedTimelineBars({
            categories: ["Q1"],
            series: [barSeries("A", [1])],
            forecastStart: 1e39,
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("forecastStart");
    expect(
      expectF10Error(
        () =>
          stackedTimelineBars({
            categories: ["Q1", "Q2"],
            series: [{ name: "Raw", values: [1, Number.NaN] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[1]");

    // Type-level parity with ChartSpec union and chart() leaf builder.
    const leaf = chart(spec, { label: "mix" });
    expect(leaf).toEqual({ type: "chart", spec, label: "mix" });
    expectTypeOf(core).toEqualTypeOf<BarSeriesSpec>();
    expectTypeOf(spec).toEqualTypeOf<StackedTimelineBarsSpec>();
    expectTypeOf<StackedTimelineBarsSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<BarSeriesOptions>().toEqualTypeOf<{
      readonly color?: string;
      readonly valueLabels?: readonly (string | null)[];
    }>();
    expectTypeOf<AreaSeriesOptions>().toEqualTypeOf<{ readonly color?: string }>();
    expectTypeOf(stackedTimelineBars).parameter(0).toEqualTypeOf<StackedTimelineBarsOptions>();
  });

  it("builds canonical groupedBars with tuple yLim, Maybe compaction, empty marks omission, and f64 validation", () => {
    const fy23 = barSeries("FY23", [40, -0, 1e100], { color: "accent" });
    const fy24 = barSeries("FY24", [48, -12, 5e99]);

    const spec = groupedBars({
      categories: ["North", "South", "EMEA"],
      series: [fy23, false, null, undefined, fy24],
      axisLabel: "Revenue",
      valueFmt: "${:.0f}M",
      yLim: [-0, 2e100],
      showValues: false,
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [null, referenceLine(1.5e100, { label: "Cap" }), false, undefined],
    });
    assertNoUndefinedOwnProperties(spec);
    expect(spec).toEqual({
      type: "groupedBars",
      categories: ["North", "South", "EMEA"],
      series: [
        { name: "FY23", values: [40, 0, 1e100], color: "accent" },
        { name: "FY24", values: [48, -12, 5e99] },
      ],
      axisLabel: "Revenue",
      valueFmt: "${:.0f}M",
      yLim: { min: 0, max: 2e100 },
      showValues: false,
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [{ type: "referenceLine", value: 1.5e100, label: "Cap" }],
    });
    expect(Object.is(spec.yLim?.min, 0)).toBe(true);

    // Empty or all-falsy marks are omitted from canonical JSON.
    const emptyMarks = groupedBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      marks: [],
    });
    expect(Object.hasOwn(emptyMarks, "marks")).toBe(false);
    const falsyMarks = groupedBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      marks: [false, null, undefined],
    });
    expect(Object.hasOwn(falsyMarks, "marks")).toBe(false);

    // Non-array inputs reject with exact astPath.
    expect(
      expectF10Error(
        () => Reflect.apply(groupedBars, undefined, [{ categories: "Q1", series: [] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("categories");
    expect(
      expectF10Error(
        () => Reflect.apply(groupedBars, undefined, [{ categories: ["Q1"], series: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(groupedBars, undefined, [
            { categories: ["Q1"], series: [barSeries("A", [1])], marks: "bad" },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("marks");

    // Integer metadata stays f32-checked; nested series values report exact astPath.
    expect(
      expectF10Error(
        () =>
          groupedBars({
            categories: ["Q1"],
            series: [barSeries("A", [1])],
            legendNcol: 1e39,
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () =>
          groupedBars({
            categories: ["Q1", "Q2"],
            series: [{ name: "Raw", values: [1, Number.NaN] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[1]");
    expect(
      expectF10Error(
        () =>
          groupedBars({
            categories: ["Q1"],
            series: [{ name: "Raw", values: [Number.POSITIVE_INFINITY] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");
    expect(
      expectF10Error(
        () =>
          groupedBars({
            categories: ["Q1"],
            series: [{ name: "Raw", values: [Number.NEGATIVE_INFINITY] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");

    const sparse: number[] = [];
    sparse[0] = 1;
    sparse[2] = 3;
    expect(
      expectF10Error(
        () =>
          groupedBars({
            categories: ["Q1", "Q2", "Q3"],
            series: [{ name: "Raw", values: sparse }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[1]");

    expect(
      expectF10Error(
        () =>
          Reflect.apply(groupedBars, undefined, [
            { categories: ["Q1"], series: [{ name: "Raw", values: [null] }] },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(groupedBars, undefined, [
            { categories: ["Q1"], series: [{ name: "Raw", values: [undefined] }] },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");

    // Type-level parity with ChartSpec union and chart() leaf builder.
    const leaf = chart(spec, { label: "cluster" });
    expect(leaf).toEqual({ type: "chart", spec, label: "cluster" });
    expectTypeOf(spec).toEqualTypeOf<GroupedBarsSpec>();
    expectTypeOf<GroupedBarsSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf(groupedBars).parameter(0).toEqualTypeOf<GroupedBarsOptions>();
  });

  it("builds canonical varianceBridge specs via bridgeTotal/bridgeDelta/varianceBridge with Maybe compaction, -0 -> 0, f64 values, tuple yLim, and strict rejections (C02 Scenario 9)", () => {
    const start = bridgeTotal("FY25", -0);
    expect(start).toEqual({ label: "FY25", kind: "total", value: 0 });
    expect(Object.is(start.value, 0)).toBe(true);

    const bigDelta = bridgeDelta("Scale", 1e100);
    expect(bigDelta).toEqual({ label: "Scale", kind: "delta", value: 1e100 });
    const negZeroDelta = bridgeDelta("Flat", -0);
    expect(Object.is(negZeroDelta.value, 0)).toBe(true);

    const spec = varianceBridge({
      steps: [
        false,
        start,
        null,
        bigDelta,
        undefined,
        bridgeDelta("Drag", -2e99),
        bridgeTotal("FY26", 8e99),
      ],
      totalColor: "accent",
      positiveColor: "#166534",
      negativeColor: "#991b1b",
      totalLabel: "Totals",
      positiveLabel: "Gains",
      negativeLabel: "Drags",
      axisLabel: "Revenue ($M)",
      valueFmt: "${:,.0f}M",
      yLim: [-0, 2e100],
      showValues: true,
      legendLoc: "top",
      legendNcol: 3,
      marks: [
        null,
        referenceLine(5e99, { label: "Plan" }),
        false,
        callout({ categoryIndex: 1, value: 1e100, text: "Peak" }),
      ],
    });
    assertNoUndefinedOwnProperties(spec);
    expect(spec.type).toBe("varianceBridge");
    expect(spec.steps).toEqual([
      { label: "FY25", kind: "total", value: 0 },
      { label: "Scale", kind: "delta", value: 1e100 },
      { label: "Drag", kind: "delta", value: -2e99 },
      { label: "FY26", kind: "total", value: 8e99 },
    ]);
    expect(spec.yLim).toEqual({ min: 0, max: 2e100 });
    expect(Object.is(spec.yLim?.min, 0)).toBe(true);
    expect(spec.marks).toHaveLength(2);

    // Empty `marks: []` and all-falsy `marks` omit the `marks` key.
    const emptyMarks = varianceBridge({ steps: [bridgeTotal("A", 10)], marks: [] });
    expect(Object.hasOwn(emptyMarks, "marks")).toBe(false);
    const falsyMarks = varianceBridge({
      steps: [bridgeTotal("A", 10)],
      marks: [false, null, undefined],
    });
    expect(Object.hasOwn(falsyMarks, "marks")).toBe(false);

    // Non-finite, null, undefined values rejected with exact astPath.
    expect(expectF10Error(() => bridgeTotal("A", Number.NaN), "INVALID_VALUE").astPath).toBe(
      "value",
    );
    expect(
      expectF10Error(() => bridgeDelta("B", Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => bridgeDelta("B", Number.NEGATIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => Reflect.apply(bridgeTotal, undefined, ["A", null]), "INVALID_VALUE")
        .astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => Reflect.apply(bridgeDelta, undefined, ["B", undefined]), "INVALID_VALUE")
        .astPath,
    ).toBe("value");

    // Non-array `steps`/`marks`, f32 `legendNcol`, and bad raw step values.
    expect(
      expectF10Error(
        () => Reflect.apply(varianceBridge, undefined, [{ steps: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("steps");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(varianceBridge, undefined, [
            { steps: [bridgeTotal("A", 1)], marks: "bad" },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("marks");
    expect(
      expectF10Error(
        () => varianceBridge({ steps: [bridgeTotal("A", 1)], legendNcol: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () =>
          varianceBridge({
            steps: [bridgeTotal("A", 1), { label: "B", kind: "delta", value: Number.NaN }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("steps[1].value");

    // Type-level parity with ChartSpec union and chart() leaf builder.
    const leaf = chart(spec, { label: "bridge" });
    expect(leaf).toEqual({ type: "chart", spec, label: "bridge" });
    expectTypeOf<BridgeStepKind>().toEqualTypeOf<"total" | "delta">();
    expectTypeOf(start).toEqualTypeOf<VarianceBridgeStepSpec>();
    expectTypeOf(spec).toEqualTypeOf<VarianceBridgeSpec>();
    expectTypeOf<VarianceBridgeSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf(varianceBridge).parameter(0).toEqualTypeOf<VarianceBridgeOptions>();
  });
});

describe("C03 Scenario 10 (builders): horizontalBars and groupedHorizontalBars builders", () => {
  it("constructs horizontalBars and groupedHorizontalBars with exact canonical key order, xLim shorthands, Maybe compaction, -0 -> 0, and f64 support", () => {
    const rawCats = ["Alpha", "Beta", "Gamma"];
    const rawVals = [1e100, -0, -25.5];
    const hb = horizontalBars({
      categories: rawCats,
      values: rawVals,
      highlightIndex: -0,
      barColor: "#a1a1a1",
      highlightColor: "accent",
      barLabel: "Peers",
      highlightLabel: "Focus",
      axisLabel: "Revenue ($M)",
      valueFmt: "${:,.1f}M",
      xLim: [-5e99, 2e100],
      showValues: true,
      legendLoc: "top",
      legendNcol: 2,
      marks: [
        false,
        referenceLine(-0, { label: "Zero" }),
        null,
        callout({ categoryIndex: 0, value: 1e100, text: "Top" }),
        undefined,
      ],
    });
    rawCats.push("Mutated");
    rawVals.push(999);

    assertNoUndefinedOwnProperties(hb);
    expect(Object.keys(hb)).toEqual([
      "type",
      "categories",
      "values",
      "highlightIndex",
      "barColor",
      "highlightColor",
      "barLabel",
      "highlightLabel",
      "axisLabel",
      "valueFmt",
      "xLim",
      "showValues",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(hb.categories).toEqual(["Alpha", "Beta", "Gamma"]);
    expect(hb.values).toEqual([1e100, 0, -25.5]);
    expect(Object.is(hb.values[1], 0)).toBe(true);
    expect(Object.is(hb.highlightIndex, 0)).toBe(true);
    expect(hb.xLim).toEqual({ min: -5e99, max: 2e100 });
    expect(hb.marks).toEqual([
      { type: "referenceLine", value: 0, label: "Zero" },
      { type: "callout", categoryIndex: 0, value: 1e100, text: "Top" },
    ]);

    const hbEmptyMarks = horizontalBars({
      categories: ["A"],
      values: [1],
      xLim: { min: -0, max: 10 },
      marks: [false, null, undefined],
    });
    expect(Object.hasOwn(hbEmptyMarks, "marks")).toBe(false);
    expect(Object.is(hbEmptyMarks.xLim?.min, 0)).toBe(true);

    const hbBySign = horizontalBars({
      categories: ["Queenstown", "Auckland"],
      values: [0.03, -0.047],
      colorMode: "bySign",
      highlightIndex: 1,
      positiveColor: "#15803d",
      negativeColor: "#b91c1c",
      highlightColor: "accent",
      positiveLabel: "YoY Gain",
      negativeLabel: "YoY Decline",
      highlightLabel: "Auckland",
      valueFmt: "{:+.1%}",
    });
    assertNoUndefinedOwnProperties(hbBySign);
    expect(Object.keys(hbBySign)).toEqual([
      "type",
      "categories",
      "values",
      "colorMode",
      "highlightIndex",
      "positiveColor",
      "negativeColor",
      "highlightColor",
      "positiveLabel",
      "negativeLabel",
      "highlightLabel",
      "valueFmt",
    ]);
    expectTypeOf(hbBySign.colorMode).toEqualTypeOf<BarColorMode | undefined>();

    const ghb = groupedHorizontalBars({
      categories: ["Americas", "EMEA"],
      series: [
        barSeries("FY25", [1e100, -0], { color: "accent" }),
        false,
        null,
        undefined,
        barSeries("FY26", [2e100, 50]),
      ],
      axisLabel: "Share (%)",
      valueFmt: "{:.0f}%",
      xLim: [-0, 3e100],
      showValues: false,
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [referenceLine(1.5e100)],
    });
    assertNoUndefinedOwnProperties(ghb);
    expect(Object.keys(ghb)).toEqual([
      "type",
      "categories",
      "series",
      "axisLabel",
      "valueFmt",
      "xLim",
      "showValues",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(Object.is(ghb.series[0]?.values[1], 0)).toBe(true);
    expect(Object.is(ghb.xLim?.min, 0)).toBe(true);
    expect(ghb.xLim).toEqual({ min: 0, max: 3e100 });

    const ghbEmptyMarks = groupedHorizontalBars({
      categories: ["A"],
      series: [barSeries("S", [1])],
      marks: [],
    });
    expect(Object.hasOwn(ghbEmptyMarks, "marks")).toBe(false);

    // Rejections with exact astPaths.
    expect(
      expectF10Error(
        () => horizontalBars({ categories: ["A"], values: [1], highlightIndex: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("highlightIndex");
    expect(
      expectF10Error(
        () => horizontalBars({ categories: ["A"], values: [Number.NaN] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[0]");
    const badTupleErr = expectF10Error(
      () =>
        Reflect.apply(horizontalBars, undefined, [{ categories: ["A"], values: [1], xLim: [0] }]),
      "INVALID_VALUE",
    );
    expect(badTupleErr.astPath).toBe("xLim");
    expect(badTupleErr.message).not.toContain("yLim");
    expect(
      expectF10Error(
        () =>
          horizontalBars({ categories: ["A"], values: [1], xLim: [0, Number.POSITIVE_INFINITY] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("xLim.max");
    expect(
      expectF10Error(
        () =>
          groupedHorizontalBars({
            categories: ["A"],
            series: [{ name: "S", values: [Number.NEGATIVE_INFINITY] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(chart, undefined, [
            { type: "horizontalBars", categories: ["A"], values: [1], xLim: [0, 10] },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.xLim");

    const sparseVals: number[] = [];
    sparseVals[0] = 1;
    sparseVals[2] = 3;
    expect(
      expectF10Error(
        () => horizontalBars({ categories: ["A", "B", "C"], values: sparseVals }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[1]");

    // Type-level parity with ChartSpec union.
    expect(chart(hb, { label: "hb" })).toEqual({ type: "chart", spec: hb, label: "hb" });
    expect(chart(ghb, { label: "ghb" })).toEqual({ type: "chart", spec: ghb, label: "ghb" });
    expectTypeOf(hb).toEqualTypeOf<HorizontalBarsSpec>();
    expectTypeOf(ghb).toEqualTypeOf<GroupedHorizontalBarsSpec>();
    expectTypeOf<HorizontalBarsSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<GroupedHorizontalBarsSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf(horizontalBars).parameter(0).toEqualTypeOf<HorizontalBarsOptions>();
    expectTypeOf(groupedHorizontalBars).parameter(0).toEqualTypeOf<GroupedHorizontalBarsOptions>();
  });

  it("builds canonical stackedHorizontalBars with exact Rust DTO key order, tuple xLim, segmentLabels, Maybe compaction, -0 -> 0, f64 values, and strict rejections (Scenario 9)", () => {
    const shb = stackedHorizontalBars({
      categories: ["Engineering", "Go-to-Market"],
      series: [
        barSeries("Core", [1e100, -0], { color: "accent" }),
        false,
        null,
        undefined,
        barSeries("Growth", [2e100, 50]),
      ],
      axisLabel: "Share of Budget",
      valueFmt: "{:.0%}",
      xLim: [-0, 3e100],
      showTotals: false,
      segmentLabels: "fit",
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [false, referenceLine(1.5e100, { label: "Mid" }), null, undefined],
    });
    assertNoUndefinedOwnProperties(shb);
    expect(Object.keys(shb)).toEqual([
      "type",
      "categories",
      "series",
      "axisLabel",
      "valueFmt",
      "xLim",
      "showTotals",
      "segmentLabels",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(shb).toEqual({
      type: "stackedHorizontalBars",
      categories: ["Engineering", "Go-to-Market"],
      series: [
        { name: "Core", values: [1e100, 0], color: "accent" },
        { name: "Growth", values: [2e100, 50] },
      ],
      axisLabel: "Share of Budget",
      valueFmt: "{:.0%}",
      xLim: { min: 0, max: 3e100 },
      showTotals: false,
      segmentLabels: "fit",
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [{ type: "referenceLine", value: 1.5e100, label: "Mid" }],
    });
    expect(Object.is(shb.series[0]?.values[1], 0)).toBe(true);
    expect(Object.is(shb.xLim?.min, 0)).toBe(true);

    const minimal = stackedHorizontalBars({
      categories: ["A"],
      series: [barSeries("S", [1])],
      marks: [],
    });
    assertNoUndefinedOwnProperties(minimal);
    expect(Object.hasOwn(minimal, "marks")).toBe(false);
    expect(Object.hasOwn(minimal, "segmentLabels")).toBe(false);
    expect(Object.hasOwn(minimal, "showTotals")).toBe(false);

    expect(
      expectF10Error(
        () =>
          stackedHorizontalBars({
            categories: ["A"],
            series: [{ name: "S", values: [Number.NaN] }],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series[0].values[0]");
    expect(
      expectF10Error(
        () =>
          stackedHorizontalBars({
            categories: ["A"],
            series: [barSeries("S", [1])],
            xLim: [0, Number.POSITIVE_INFINITY],
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("xLim.max");
    expect(
      expectF10Error(
        () =>
          stackedHorizontalBars({
            categories: ["A"],
            series: [barSeries("S", [1])],
            legendNcol: 1e39,
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");

    expect(chart(shb, { label: "shb" })).toEqual({ type: "chart", spec: shb, label: "shb" });
    expectTypeOf(shb).toEqualTypeOf<StackedHorizontalBarsSpec>();
    expectTypeOf<StackedHorizontalBarsSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<SegmentLabelMode>().toEqualTypeOf<"none" | "fit">();
    expectTypeOf(stackedHorizontalBars).parameter(0).toEqualTypeOf<StackedHorizontalBarsOptions>();
  });

  it("builds canonical footballField & footballFieldRange with exact Rust DTO key order, tuple xLim, Maybe compaction, -0 -> 0, f64 values, and strict rejections (C04 Scenario 9)", () => {
    const r0 = footballFieldRange("DCF", -0, 2e100, { midpoint: -0, color: "accent" });
    const r1 = footballFieldRange("Comps", 1e100, 1.8e100);
    assertNoUndefinedOwnProperties(r0);
    assertNoUndefinedOwnProperties(r1);
    expect(Object.keys(r0)).toEqual(["label", "low", "high", "midpoint", "color"]);
    expect(Object.keys(r1)).toEqual(["label", "low", "high"]);
    expect(Object.is(r0.low, 0)).toBe(true);
    expect(Object.is(r0.midpoint, 0)).toBe(true);

    // Deliberately pass options out of canonical order to confirm canonical output ordering.
    const ff = footballField({
      marks: [false, referenceLine(1.5e100, { label: "Spot" }), null, undefined],
      legendNcol: 2,
      legendLoc: "top",
      showValues: false,
      domainMode: "zeroAnchored",
      xLim: [-0, 3e100],
      valueFmt: "${:,.0f}",
      axisLabel: "Share Price ($)",
      midpointLabel: "Midpoint",
      rangeLabel: "Valuation Range",
      midpointColor: "#d97706",
      barColor: "#00356b",
      ranges: [r0, false, null, undefined, r1],
    });
    assertNoUndefinedOwnProperties(ff);
    expect(Object.keys(ff)).toEqual([
      "type",
      "ranges",
      "barColor",
      "midpointColor",
      "rangeLabel",
      "midpointLabel",
      "axisLabel",
      "valueFmt",
      "xLim",
      "domainMode",
      "showValues",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(ff).toEqual({
      type: "footballField",
      ranges: [
        { label: "DCF", low: 0, high: 2e100, midpoint: 0, color: "accent" },
        { label: "Comps", low: 1e100, high: 1.8e100 },
      ],
      barColor: "#00356b",
      midpointColor: "#d97706",
      rangeLabel: "Valuation Range",
      midpointLabel: "Midpoint",
      axisLabel: "Share Price ($)",
      valueFmt: "${:,.0f}",
      xLim: { min: 0, max: 3e100 },
      domainMode: "zeroAnchored",
      showValues: false,
      legendLoc: "top",
      legendNcol: 2,
      marks: [{ type: "referenceLine", value: 1.5e100, label: "Spot" }],
    });
    expect(Object.is(ff.xLim?.min, 0)).toBe(true);

    // Empty and all-falsy marks omitted.
    expect(Object.hasOwn(footballField({ ranges: [r1], marks: [] }), "marks")).toBe(false);
    expect(
      Object.hasOwn(footballField({ ranges: [r1], marks: [false, null, undefined] }), "marks"),
    ).toBe(false);

    // Rejections with exact astPath.
    expect(
      expectF10Error(
        () => Reflect.apply(footballFieldRange, undefined, ["DCF", 10, 20, { midpoint: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("midpoint");
    expect(
      expectF10Error(() => footballFieldRange("DCF", Number.NaN, 20), "INVALID_VALUE").astPath,
    ).toBe("low");
    expect(
      expectF10Error(
        () => Reflect.apply(footballField, undefined, [{ ranges: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("ranges");
    expect(
      expectF10Error(() => footballField({ ranges: [r1], legendNcol: 1e39 }), "INVALID_VALUE")
        .astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () => footballField({ ranges: [r1], xLim: [0, Number.POSITIVE_INFINITY] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("xLim.max");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(chart, undefined, [{ type: "footballField", ranges: [r1], xLim: [0, 10] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.xLim");

    const sparseRanges: unknown[] = [];
    sparseRanges[1] = r1;
    expect(
      expectF10Error(
        () => Reflect.apply(chart, undefined, [{ type: "footballField", ranges: sparseRanges }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.ranges[0]");

    expect(chart(ff, { label: "ff" })).toEqual({ type: "chart", spec: ff, label: "ff" });
    expectTypeOf(r0).toEqualTypeOf<FootballFieldRangeSpec>();
    expectTypeOf(ff).toEqualTypeOf<FootballFieldSpec>();
    expectTypeOf<FootballFieldSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<FootballFieldRangeOptions>().toEqualTypeOf<{
      readonly midpoint?: number;
      readonly color?: string;
      readonly lowColor?: string;
      readonly highColor?: string;
    }>();
    expectTypeOf<FootballFieldColorMode>().toEqualTypeOf<"uniform" | "diverging">();
    expectTypeOf(footballField).parameter(0).toEqualTypeOf<FootballFieldOptions>();

    // Diverging mode builder: canonical key order on range & chart, omits colorMode when omitted.
    expect(Object.hasOwn(ff, "colorMode")).toBe(false);
    const dr0 = footballFieldRange("WACC", 85, 145, {
      highColor: "#b91c1c",
      lowColor: "#15803d",
      midpoint: 115,
    });
    assertNoUndefinedOwnProperties(dr0);
    expect(Object.keys(dr0)).toEqual(["label", "low", "high", "midpoint", "lowColor", "highColor"]);
    const ffDiv = footballField({
      marks: [referenceLine(115)],
      legendNcol: 3,
      legendLoc: "top",
      showValues: true,
      domainMode: "autoFit",
      xLim: [80, 150],
      valueFmt: "${:,.0f}",
      axisLabel: "Implied Price",
      midpointLabel: "Base",
      highLabel: "Upside",
      lowLabel: "Downside",
      midpointColor: "ink",
      highColor: "#16a34a",
      lowColor: "#dc2626",
      colorMode: "diverging",
      ranges: [dr0],
    });
    assertNoUndefinedOwnProperties(ffDiv);
    expect(Object.keys(ffDiv)).toEqual([
      "type",
      "ranges",
      "colorMode",
      "lowColor",
      "highColor",
      "midpointColor",
      "lowLabel",
      "highLabel",
      "midpointLabel",
      "axisLabel",
      "valueFmt",
      "xLim",
      "domainMode",
      "showValues",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(ffDiv.colorMode).toBe("diverging");
    expect(ffDiv.lowColor).toBe("#dc2626");
    expect(ffDiv.highColor).toBe("#16a34a");
    expect(ffDiv.lowLabel).toBe("Downside");
    expect(ffDiv.highLabel).toBe("Upside");
  });
});

describe("C05 Scenario 9 (builders): referenceLine, valueBand, categoryBand & pointMarker", () => {
  it("constructs canonical marks matching Rust DTO key order, normalizes -0, supports f64, and rejects invalid numbers eagerly", () => {
    const rl = referenceLine(-0, {
      label: "Target",
      labelPlacement: "legend",
      color: "accent",
      lineStyle: "dashed",
    });
    assertNoUndefinedOwnProperties(rl);
    expect(Object.keys(rl)).toEqual([
      "type",
      "value",
      "label",
      "labelPlacement",
      "color",
      "lineStyle",
    ]);
    expect(Object.is(rl.value, 0)).toBe(true);

    const vb = valueBand(-1e308, 1e308, {
      label: "Range",
      labelPlacement: "inline",
      color: "#2563eb80",
      opacity: -0,
      edgeStyle: "dotted",
    });
    assertNoUndefinedOwnProperties(vb);
    expect(Object.keys(vb)).toEqual([
      "type",
      "span",
      "label",
      "labelPlacement",
      "color",
      "opacity",
      "edgeStyle",
    ]);
    expect(Object.keys(vb.span)).toEqual(["type", "start", "end"]);
    expect(Object.is(vb.opacity, 0)).toBe(true);

    const cb = categoryBand(-0, 2, {
      label: "Forecast",
      labelPlacement: "legend",
    });
    assertNoUndefinedOwnProperties(cb);
    expect(Object.keys(cb)).toEqual(["type", "span", "label", "labelPlacement"]);
    expect(Object.keys(cb.span)).toEqual(["type", "startIndex", "endIndex"]);
    expect(cb.span.type === "category" && Object.is(cb.span.startIndex, 0)).toBe(true);
    expect(Object.hasOwn(cb, "opacity")).toBe(false);
    expect(Object.hasOwn(cb, "edgeStyle")).toBe(false);

    const pm = pointMarker({
      categoryIndex: -0,
      value: 1e100,
      shape: "triangleUp",
      label: "Peak",
      labelPlacement: "legend",
      color: "ink",
    });
    assertNoUndefinedOwnProperties(pm);
    expect(Object.keys(pm)).toEqual([
      "type",
      "categoryIndex",
      "value",
      "shape",
      "label",
      "labelPlacement",
      "color",
    ]);
    expect(Object.is(pm.categoryIndex, 0)).toBe(true);
    expect(pm.value).toBe(1e100);

    // Minimal variants omit optional keys.
    const minVb = valueBand(10, 20);
    expect(Object.keys(minVb)).toEqual(["type", "span"]);
    const minPm = pointMarker({ categoryIndex: 1, value: 42 });
    expect(Object.keys(minPm)).toEqual(["type", "categoryIndex", "value"]);

    // Maybe compaction inside preset marks.
    const tb = timelineBars({
      categories: ["A", "B", "C"],
      values: [1, 2, 3],
      marks: [false, rl, null, vb, undefined, cb, pm],
    });
    expect(tb.marks).toEqual([rl, vb, cb, pm]);

    // Eager error astPaths.
    expect(expectF10Error(() => valueBand(Number.NaN, 10), "INVALID_VALUE").astPath).toBe(
      "span.start",
    );
    expect(
      expectF10Error(() => valueBand(0, Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("span.end");
    expect(expectF10Error(() => valueBand(0, 10, { opacity: 1e39 }), "INVALID_VALUE").astPath).toBe(
      "opacity",
    );
    expect(expectF10Error(() => categoryBand(1e39, 1), "INVALID_VALUE").astPath).toBe(
      "span.startIndex",
    );
    expect(expectF10Error(() => categoryBand(0, 1e39), "INVALID_VALUE").astPath).toBe(
      "span.endIndex",
    );
    expect(
      expectF10Error(() => pointMarker({ categoryIndex: 1e39, value: 1 }), "INVALID_VALUE").astPath,
    ).toBe("categoryIndex");
    expect(
      expectF10Error(
        () => pointMarker({ categoryIndex: 0, value: Number.NEGATIVE_INFINITY }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("value");

    // Type-level parity with exported SDK types.
    expectTypeOf(rl).toEqualTypeOf<ReferenceLineMarkSpec>();
    expectTypeOf(vb).toEqualTypeOf<BandMarkSpec>();
    expectTypeOf(cb).toEqualTypeOf<BandMarkSpec>();
    expectTypeOf(pm).toEqualTypeOf<PointMarkerMarkSpec>();
    expectTypeOf<BandMarkSpec>().toMatchTypeOf<ChartMarkSpec>();
    expectTypeOf<PointMarkerMarkSpec>().toMatchTypeOf<ChartMarkSpec>();
    expectTypeOf<ValueBandSpanSpec>().toMatchTypeOf<BandSpanSpec>();
    expectTypeOf<CategoryBandSpanSpec>().toMatchTypeOf<BandSpanSpec>();
    expectTypeOf<MarkLabelPlacement>().toEqualTypeOf<"inline" | "legend">();
    expectTypeOf(referenceLine).parameter(1).toEqualTypeOf<ReferenceLineOptions | undefined>();
    expectTypeOf(valueBand).parameter(2).toEqualTypeOf<BandOptions | undefined>();
    expectTypeOf(categoryBand).parameter(2).toEqualTypeOf<BandOptions | undefined>();
    expectTypeOf(pointMarker).parameter(0).toEqualTypeOf<PointMarkerOptions>();
  });

  it("rejects non-object options and self-referential top-level objects on chart builders (Scenario 15)", () => {
    const builders: readonly (readonly [string, (...args: never[]) => unknown])[] = [
      ["pointMarker", pointMarker],
      ["callout", callout],
      ["growthArrow", growthArrow],
      ["lineOverlay", lineOverlay],
      ["timelineBars", timelineBars],
      ["stackedTimelineBars", stackedTimelineBars],
      ["groupedBars", groupedBars],
      ["multiScenarioLines", multiScenarioLines],
      ["varianceBridge", varianceBridge],
      ["horizontalBars", horizontalBars],
      ["groupedHorizontalBars", groupedHorizontalBars],
      ["stackedHorizontalBars", stackedHorizontalBars],
      ["footballField", footballField],
    ];
    const invalidInputs: readonly unknown[] = [null, undefined, 42, "bad", true, []];
    for (const [name, fn] of builders) {
      for (const bad of invalidInputs) {
        const err = expectF10Error(() => Reflect.apply(fn, undefined, [bad]), "INVALID_VALUE");
        expect(err.message, `${name}(${String(bad)})`).toMatch(/expected object/);
      }
    }

    // Self-referential top-level `options` objects must be caught via original reference in `seen`
    // even though preset builders spread `{ ...options, ... }` before normalizing.
    const selfYLimCases: readonly (readonly [
      string,
      (...args: never[]) => unknown,
      Record<string, unknown>,
      "yLim" | "xLim",
    ])[] = [
      ["timelineBars", timelineBars, { categories: ["A"], values: [1] }, "yLim"],
      [
        "stackedTimelineBars",
        stackedTimelineBars,
        { categories: ["A"], series: [{ name: "S", values: [1] }] },
        "yLim",
      ],
      [
        "groupedBars",
        groupedBars,
        { categories: ["A"], series: [{ name: "S", values: [1] }] },
        "yLim",
      ],
      [
        "multiScenarioLines",
        multiScenarioLines,
        { categories: ["A"], series: [{ name: "S", values: [1] }] },
        "yLim",
      ],
      [
        "varianceBridge",
        varianceBridge,
        { steps: [{ label: "A", kind: "total", value: 1 }] },
        "yLim",
      ],
      ["horizontalBars", horizontalBars, { categories: ["A"], values: [1] }, "xLim"],
      [
        "groupedHorizontalBars",
        groupedHorizontalBars,
        { categories: ["A"], series: [{ name: "S", values: [1] }] },
        "xLim",
      ],
      [
        "stackedHorizontalBars",
        stackedHorizontalBars,
        { categories: ["A"], series: [{ name: "S", values: [1] }] },
        "xLim",
      ],
      ["footballField", footballField, { ranges: [{ label: "A", low: 1, high: 2 }] }, "xLim"],
    ];
    for (const [name, fn, opts, limKey] of selfYLimCases) {
      opts[limKey] = opts;
      const err = expectF10Error(() => Reflect.apply(fn, undefined, [opts]), "INVALID_VALUE");
      expect(err.astPath, `${name}.${limKey}`).toBe(limKey);
      expect(err.message, `${name}.${limKey}`).toMatch(/cyclic reference/);
    }
  });

  it("constructs growthArrow() specs with -0 normalization, f64 endpoints, optional color omission, and eager validation (C06 Scenario 12)", () => {
    const minimal = growthArrow({
      startIndex: -0,
      endIndex: 4,
      startValue: -0,
      endValue: 1.5e100,
      label: "+16.7% CAGR",
    });
    assertNoUndefinedOwnProperties(minimal);
    expect(minimal).toEqual({
      type: "growthArrow",
      startIndex: 0,
      endIndex: 4,
      startValue: 0,
      endValue: 1.5e100,
      label: "+16.7% CAGR",
    });
    expect(Object.hasOwn(minimal, "color")).toBe(false);
    expect(Object.is(minimal.startIndex, 0)).toBe(true);
    expect(Object.is(minimal.startValue, 0)).toBe(true);

    const colored = growthArrow({
      startIndex: 3,
      endIndex: 0,
      startValue: 200,
      endValue: -0,
      label: "-100%",
      color: "accent",
    });
    expect(colored).toEqual({
      type: "growthArrow",
      startIndex: 3,
      endIndex: 0,
      startValue: 200,
      endValue: 0,
      label: "-100%",
      color: "accent",
    });
    expect(Object.is(colored.endValue, 0)).toBe(true);

    expectTypeOf(minimal).toEqualTypeOf<GrowthArrowMarkSpec>();
    expectTypeOf<GrowthArrowMarkSpec>().toMatchTypeOf<ChartMarkSpec>();
    expectTypeOf(growthArrow).parameter(0).toEqualTypeOf<GrowthArrowOptions>();

    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 1e39,
            endIndex: 1,
            startValue: 10,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("startIndex");
    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: Number.POSITIVE_INFINITY,
            startValue: 10,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("endIndex");
    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: 1,
            startValue: Number.NaN,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("startValue");
    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: 1,
            startValue: 10,
            endValue: Number.NEGATIVE_INFINITY,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("endValue");

    // Optional startSeriesIndex / endSeriesIndex omission, -0 -> 0 normalization, and finite checks.
    expect(Object.hasOwn(minimal, "startSeriesIndex")).toBe(false);
    expect(Object.hasOwn(minimal, "endSeriesIndex")).toBe(false);
    const anchored = growthArrow({
      startIndex: 1,
      endIndex: 1,
      startSeriesIndex: -0,
      endSeriesIndex: 2,
      startValue: 100,
      endValue: 140,
      label: "+40",
    });
    assertNoUndefinedOwnProperties(anchored);
    expect(anchored).toEqual({
      type: "growthArrow",
      startIndex: 1,
      endIndex: 1,
      startSeriesIndex: 0,
      endSeriesIndex: 2,
      startValue: 100,
      endValue: 140,
      label: "+40",
    });
    expect(Object.is(anchored.startSeriesIndex, 0)).toBe(true);

    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: 1,
            startSeriesIndex: Number.NaN,
            startValue: 10,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("startSeriesIndex");
    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: 1,
            endSeriesIndex: Number.POSITIVE_INFINITY,
            startValue: 10,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("endSeriesIndex");
    expect(
      expectF10Error(
        () =>
          growthArrow({
            startIndex: 0,
            endIndex: 1,
            startSeriesIndex: 1e39,
            startValue: 10,
            endValue: 20,
            label: "+10",
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("startSeriesIndex");
  });
});

describe("C07 Scenario 11 (builders): lineOverlay builder", () => {
  it("constructs canonical primary and secondary lineOverlay specs with tuple yLim, -0 -> 0, key order, and eager validation", () => {
    const rawVals: (number | null)[] = [-0, null, 1e100];
    const prim = lineOverlay({
      values: rawVals,
      axis: { type: "primary" },
    });
    rawVals.push(999);
    assertNoUndefinedOwnProperties(prim);
    expect(Object.keys(prim)).toEqual(["type", "values", "axis"]);
    expect(prim).toEqual({
      type: "lineOverlay",
      values: [0, null, 1e100],
      axis: { type: "primary" },
    });
    expect(Object.is(prim.values[0], 0)).toBe(true);

    const sec = lineOverlay({
      showValues: true,
      marker: "triangleUp",
      lineStyle: "dashed",
      color: "accent",
      label: "EBITDA Margin",
      axis: {
        domainMode: "zeroAnchored",
        yLim: [-0, 1],
        valueFmt: "{:.0%}",
        axisLabel: "Margin (%)",
        type: "secondary",
      },
      values: [0.22, null, -0, 0.31],
    });
    assertNoUndefinedOwnProperties(sec);
    expect(Object.keys(sec)).toEqual([
      "type",
      "values",
      "axis",
      "label",
      "color",
      "lineStyle",
      "marker",
      "showValues",
    ]);
    expect(Object.keys(sec.axis)).toEqual(["type", "axisLabel", "valueFmt", "yLim", "domainMode"]);
    expect(sec).toEqual({
      type: "lineOverlay",
      values: [0.22, null, 0, 0.31],
      axis: {
        type: "secondary",
        axisLabel: "Margin (%)",
        valueFmt: "{:.0%}",
        yLim: { min: 0, max: 1 },
        domainMode: "zeroAnchored",
      },
      label: "EBITDA Margin",
      color: "accent",
      lineStyle: "dashed",
      marker: "triangleUp",
      showValues: true,
    });
    expect(Object.is(sec.values[2], 0)).toBe(true);
    if (sec.axis.type === "secondary") {
      expect(Object.is(sec.axis.yLim?.min, 0)).toBe(true);
    }

    // Strict validation & exact astPaths.
    const sparse: (number | null)[] = [];
    sparse[0] = 0.2;
    sparse[2] = 0.4;
    expect(
      expectF10Error(
        () => lineOverlay({ values: sparse, axis: { type: "primary" } }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[1]");
    expect(
      expectF10Error(
        () => lineOverlay({ values: [Number.NaN], axis: { type: "primary" } }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("values[0]");
    expect(
      expectF10Error(
        () =>
          lineOverlay({
            values: [0.2],
            axis: { type: "secondary", yLim: [0, Number.POSITIVE_INFINITY] },
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("axis.yLim.max");
    expect(
      expectF10Error(
        () => Reflect.apply(lineOverlay, undefined, [{ values: [0.2], axis: { type: "bad" } }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("axis.type");
    const selfRef: { values: number[]; axis?: unknown } = { values: [1] };
    selfRef.axis = selfRef;
    expect(
      expectF10Error(() => Reflect.apply(lineOverlay, undefined, [selfRef]), "INVALID_VALUE")
        .astPath,
    ).toBe("axis");

    // Type-level parity checks.
    expectTypeOf(prim).toEqualTypeOf<LineOverlayMarkSpec>();
    expectTypeOf<LineOverlayMarkSpec>().toMatchTypeOf<ChartMarkSpec>();
    expectTypeOf<PrimaryLineOverlayAxisSpec>().toMatchTypeOf<LineOverlayAxisSpec>();
    expectTypeOf<SecondaryLineOverlayAxisSpec>().toMatchTypeOf<LineOverlayAxisSpec>();
    expectTypeOf<SecondaryLineOverlayAxisInput>().toMatchTypeOf<LineOverlayAxisInput>();
    expectTypeOf(lineOverlay).parameter(0).toEqualTypeOf<LineOverlayOptions>();
  });
});

describe("C08 Scenario 12 (builders): scatter, bubble, series & XY overlay mark builders", () => {
  it("constructs canonical scatter, bubble, series & XY marks in exact Rust DTO key order with -0 -> 0, f64 values, tuple limits, Maybe compaction, and strict rejections", () => {
    const rawScatterPts: ScatterPointSpec[] = [
      { x: -0, y: 1e100, label: "Origin" },
      { x: -2e100, y: -0 },
    ];
    const ss0 = scatterSeries("Growth", rawScatterPts, { color: "accent", shape: "diamond" });
    const ss1 = scatterSeries("Value", [{ x: 10, y: 20 }]);
    rawScatterPts.push({ x: 999, y: 999 });
    expect(ss0.points).toHaveLength(2);
    assertNoUndefinedOwnProperties(ss0);
    assertNoUndefinedOwnProperties(ss1);
    expect(Object.keys(ss0)).toEqual(["name", "points", "color", "shape"]);
    expect(Object.keys(ss1)).toEqual(["name", "points"]);
    expect(Object.keys(ss0.points[0] ?? {})).toEqual(["x", "y", "label"]);
    expect(Object.keys(ss0.points[1] ?? {})).toEqual(["x", "y"]);
    expect(Object.is(ss0.points[0]?.x, 0)).toBe(true);
    expect(Object.is(ss0.points[1]?.y, 0)).toBe(true);

    const xrl = xReferenceLine(-0, {
      label: "Zero X",
      labelPlacement: "inline",
      color: "ink",
      lineStyle: "dashed",
    });
    const yrl = yReferenceLine(1.5e100, { label: "Target Y", labelPlacement: "legend" });
    const xb = xBand(-1e308, 1e308, {
      label: "Band X",
      labelPlacement: "inline",
      color: "accent",
      opacity: -0,
      edgeStyle: "dotted",
    });
    const yb = yBand(-0, 50);
    const pm = xyPointMarker({
      x: -0,
      y: 1e100,
      shape: "plus",
      label: "Peer",
      labelPlacement: "legend",
      color: "#112233",
    });
    const co = xyCallout({ x: 1e100, y: -0, text: "Leader", color: "accent" });

    for (const mark of [xrl, yrl, xb, yb, pm, co]) {
      assertNoUndefinedOwnProperties(mark);
    }
    expect(Object.keys(xrl)).toEqual([
      "type",
      "axis",
      "value",
      "label",
      "labelPlacement",
      "color",
      "lineStyle",
    ]);
    expect(Object.keys(yrl)).toEqual(["type", "axis", "value", "label", "labelPlacement"]);
    expect(xrl.axis).toBe("x");
    expect(yrl.axis).toBe("y");
    expect(Object.is(xrl.value, 0)).toBe(true);
    expect(Object.keys(xb)).toEqual([
      "type",
      "span",
      "label",
      "labelPlacement",
      "color",
      "opacity",
      "edgeStyle",
    ]);
    expect(Object.keys(xb.span)).toEqual(["type", "start", "end"]);
    expect(xb.span.type).toBe("x");
    expect(Object.is(xb.opacity, 0)).toBe(true);
    expect(Object.keys(yb)).toEqual(["type", "span"]);
    expect(yb.span.type).toBe("y");
    expect(Object.is(yb.span.start, 0)).toBe(true);
    expect(Object.keys(pm)).toEqual([
      "type",
      "x",
      "y",
      "shape",
      "label",
      "labelPlacement",
      "color",
    ]);
    expect(Object.is(pm.x, 0)).toBe(true);
    expect(Object.keys(co)).toEqual(["type", "x", "y", "text", "color"]);
    expect(Object.is(co.y, 0)).toBe(true);

    // Out-of-order scatter options yield canonical Rust DTO key order.
    const sc = scatter({
      marks: [false, xrl, null, yrl, undefined, xb, yb, pm, co],
      legendNcol: 3,
      legendLoc: "top",
      yDomainMode: "zeroAnchored",
      xDomainMode: "autoFit",
      yLim: [-0, 2e100],
      xLim: [-3e100, -0],
      yValueFmt: "{:.1%}",
      xValueFmt: "{:.0f}x",
      yAxisLabel: "EBITDA Margin",
      xAxisLabel: "EV / Sales",
      series: [false, ss0, null, undefined, ss1],
    });
    assertNoUndefinedOwnProperties(sc);
    expect(Object.keys(sc)).toEqual([
      "type",
      "series",
      "xAxisLabel",
      "yAxisLabel",
      "xValueFmt",
      "yValueFmt",
      "xLim",
      "yLim",
      "xDomainMode",
      "yDomainMode",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(sc.xLim).toEqual({ min: -3e100, max: 0 });
    expect(sc.yLim).toEqual({ min: 0, max: 2e100 });
    expect(Object.is(sc.xLim?.max, 0)).toBe(true);
    expect(Object.is(sc.yLim?.min, 0)).toBe(true);
    expect(sc.series).toEqual([ss0, ss1]);
    expect(sc.marks).toEqual([xrl, yrl, xb, yb, pm, co]);

    // Bubble series & out-of-order bubble options yield canonical Rust DTO key order.
    const rawBubblePts: BubblePointSpec[] = [
      { x: -0, y: 20, size: 1e100, label: "Mega" },
      { x: 12, y: -0, size: 25 },
    ];
    const bs0 = bubbleSeries("Core", rawBubblePts, { color: "accent" });
    const bs1 = bubbleSeries("Other", [{ x: 4, y: 8, size: 10 }]);
    rawBubblePts.pop();
    expect(bs0.points).toHaveLength(2);
    assertNoUndefinedOwnProperties(bs0);
    assertNoUndefinedOwnProperties(bs1);
    expect(Object.keys(bs0)).toEqual(["name", "points", "color"]);
    expect(Object.keys(bs1)).toEqual(["name", "points"]);
    expect(Object.keys(bs0.points[0] ?? {})).toEqual(["x", "y", "size", "label"]);
    expect(Object.keys(bs0.points[1] ?? {})).toEqual(["x", "y", "size"]);

    const bb = bubble({
      marks: [undefined, yrl, false],
      legendNcol: 2,
      legendLoc: "bottom",
      fillOpacity: -0,
      sizeLegendLoc: "top",
      sizeMax: 2e100,
      sizeFmt: "${:,.0f}M",
      sizeLabel: "Revenue",
      yDomainMode: "autoFit",
      xDomainMode: "zeroAnchored",
      yLim: [-10, 100],
      xLim: [-0, 50],
      yValueFmt: "{:.0f}%",
      xValueFmt: "{:.1f}%",
      yAxisLabel: "ROIC",
      xAxisLabel: "CAGR",
      series: [bs0, null, false, bs1, undefined],
    });
    assertNoUndefinedOwnProperties(bb);
    expect(Object.keys(bb)).toEqual([
      "type",
      "series",
      "xAxisLabel",
      "yAxisLabel",
      "xValueFmt",
      "yValueFmt",
      "xLim",
      "yLim",
      "xDomainMode",
      "yDomainMode",
      "sizeLabel",
      "sizeFmt",
      "sizeMax",
      "sizeLegendLoc",
      "fillOpacity",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(Object.is(bb.fillOpacity, 0)).toBe(true);
    expect(bb.sizeMax).toBe(2e100);
    expect(bb.xLim).toEqual({ min: 0, max: 50 });
    expect(Object.is(bb.xLim?.min, 0)).toBe(true);

    // Empty / all-falsy marks omitted.
    expect(Object.hasOwn(scatter({ series: [ss1], marks: [] }), "marks")).toBe(false);
    expect(Object.hasOwn(bubble({ series: [bs1], marks: [false, null, undefined] }), "marks")).toBe(
      false,
    );

    // Eager error astPaths.
    expect(expectF10Error(() => xReferenceLine(Number.NaN), "INVALID_VALUE").astPath).toBe("value");
    expect(
      expectF10Error(() => yReferenceLine(Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(expectF10Error(() => xBand(Number.NaN, 10), "INVALID_VALUE").astPath).toBe("span.start");
    expect(expectF10Error(() => yBand(0, Number.NEGATIVE_INFINITY), "INVALID_VALUE").astPath).toBe(
      "span.end",
    );
    expect(expectF10Error(() => xBand(0, 10, { opacity: 1e39 }), "INVALID_VALUE").astPath).toBe(
      "opacity",
    );
    expect(
      expectF10Error(() => xyPointMarker({ x: Number.NaN, y: 1 }), "INVALID_VALUE").astPath,
    ).toBe("x");
    expect(
      expectF10Error(
        () => xyCallout({ x: 1, y: Number.POSITIVE_INFINITY, text: "A" }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("y");
    expect(
      expectF10Error(() => scatter({ series: [ss1], xLim: [0, Number.NaN] }), "INVALID_VALUE")
        .astPath,
    ).toBe("xLim.max");
    expect(
      expectF10Error(
        () => bubble({ series: [bs1], yLim: [Number.NEGATIVE_INFINITY, 10] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("yLim.min");
    expect(
      expectF10Error(() => bubble({ series: [bs1], sizeMax: Number.NaN }), "INVALID_VALUE").astPath,
    ).toBe("sizeMax");
    expect(
      expectF10Error(() => bubble({ series: [bs1], fillOpacity: 1e39 }), "INVALID_VALUE").astPath,
    ).toBe("fillOpacity");
    expect(
      expectF10Error(() => scatter({ series: [ss1], legendNcol: 1e39 }), "INVALID_VALUE").astPath,
    ).toBe("legendNcol");

    const sparsePts: ScatterPointSpec[] = [];
    sparsePts[1] = { x: 1, y: 2 };
    expect(expectF10Error(() => scatterSeries("S", sparsePts), "INVALID_VALUE").astPath).toBe(
      "points[0]",
    );

    const sparseBubblePts: BubblePointSpec[] = [];
    sparseBubblePts[0] = { x: 1, y: 2, size: 3 };
    sparseBubblePts[2] = { x: 4, y: 5, size: 6 };
    expect(expectF10Error(() => bubbleSeries("B", sparseBubblePts), "INVALID_VALUE").astPath).toBe(
      "points[1]",
    );

    expect(
      expectF10Error(
        () => Reflect.apply(chart, undefined, [{ type: "scatter", series: [ss1], xLim: [0, 10] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.xLim");
    expect(
      expectF10Error(
        () => Reflect.apply(chart, undefined, [{ type: "bubble", series: [bs1], yLim: [0, 10] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("spec.yLim");

    const cyclicScatter: { series: unknown[] } = { series: [] };
    cyclicScatter.series.push(cyclicScatter);
    expect(
      expectF10Error(() => Reflect.apply(scatter, undefined, [cyclicScatter]), "INVALID_VALUE")
        .astPath,
    ).toBe("series[0]");

    expect(chart(sc, { label: "sc" })).toEqual({ type: "chart", spec: sc, label: "sc" });
    expect(chart(bb, { label: "bb" })).toEqual({ type: "chart", spec: bb, label: "bb" });

    // Type-level parity checks.
    expectTypeOf(ss0).toEqualTypeOf<ScatterSeriesSpec>();
    expectTypeOf(bs0).toEqualTypeOf<BubbleSeriesSpec>();
    expectTypeOf(sc).toEqualTypeOf<ScatterSpec>();
    expectTypeOf(bb).toEqualTypeOf<BubbleSpec>();
    expectTypeOf<ScatterSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<BubbleSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<XyAxis>().toEqualTypeOf<"x" | "y">();
    expectTypeOf<BubbleSizeLegendLoc>().toEqualTypeOf<"bottom" | "top" | "none">();
    expectTypeOf<XBandSpanSpec>().toMatchTypeOf<XyBandSpanSpec>();
    expectTypeOf<YBandSpanSpec>().toMatchTypeOf<XyBandSpanSpec>();
    expectTypeOf<XyReferenceLineMarkSpec>().toMatchTypeOf<XyChartMarkSpec>();
    expectTypeOf<XyBandMarkSpec>().toMatchTypeOf<XyChartMarkSpec>();
    expectTypeOf<XyPointMarkerMarkSpec>().toMatchTypeOf<XyChartMarkSpec>();
    expectTypeOf<XyCalloutMarkSpec>().toMatchTypeOf<XyChartMarkSpec>();
    expectTypeOf(scatter).parameter(0).toEqualTypeOf<ScatterOptions>();
    expectTypeOf(bubble).parameter(0).toEqualTypeOf<BubbleOptions>();
    expectTypeOf(scatterSeries).parameter(2).toEqualTypeOf<ScatterSeriesOptions | undefined>();
    expectTypeOf(bubbleSeries).parameter(2).toEqualTypeOf<BubbleSeriesOptions | undefined>();
    expectTypeOf(xyPointMarker).parameter(0).toEqualTypeOf<XyPointMarkerOptions>();
    expectTypeOf(xyCallout).parameter(0).toEqualTypeOf<XyCalloutOptions>();
  });
});

describe("C10 Scenario 10: pieSlice, pie, and donut canonical builders", () => {
  it("constructs canonical pieSlice, pie, and donut specs in Rust DTO key order with Maybe compaction and f64/f32 checks", () => {
    const s0 = pieSlice("Equities", 1e100, { color: "accent" });
    const s1 = pieSlice("Bonds", -0);
    const s2 = pieSlice("Cash", 25, { color: "#0f766e" });

    assertNoUndefinedOwnProperties(s0);
    assertNoUndefinedOwnProperties(s1);
    assertNoUndefinedOwnProperties(s2);
    expect(Object.keys(s0)).toEqual(["label", "value", "color"]);
    expect(Object.keys(s1)).toEqual(["label", "value"]);
    expect(s0).toEqual({ label: "Equities", value: 1e100, color: "accent" });
    expect(s1).toEqual({ label: "Bonds", value: 0 });
    expect(Object.is(s1.value, 0)).toBe(true);
    expect(Object.hasOwn(s1, "color")).toBe(false);

    // Out-of-order pie options yield exact Rust PieSpec field order + Maybe compaction.
    const rawPieSlices = [false, s0, null, undefined, s2] as const;
    const pieSpec = pie({
      legendNcol: 2,
      legendLoc: "bottom",
      labelPlacement: "outside",
      sliceLabels: "nameAndPercent",
      percentFmt: "{:.1%}",
      valueFmt: "${:,.0f}M",
      slices: rawPieSlices,
    });
    assertNoUndefinedOwnProperties(pieSpec);
    expect(Object.keys(pieSpec)).toEqual([
      "type",
      "slices",
      "valueFmt",
      "percentFmt",
      "sliceLabels",
      "labelPlacement",
      "legendLoc",
      "legendNcol",
    ]);
    expect(pieSpec).toEqual({
      type: "pie",
      slices: [s0, s2],
      valueFmt: "${:,.0f}M",
      percentFmt: "{:.1%}",
      sliceLabels: "nameAndPercent",
      labelPlacement: "outside",
      legendLoc: "bottom",
      legendNcol: 2,
    });

    // Out-of-order donut options yield exact Rust DonutSpec field order + -0 normalization.
    const donutSpec = donut({
      legendNcol: 1,
      legendLoc: "right",
      labelPlacement: "auto",
      sliceLabels: "percent",
      percentFmt: "{:.0%}",
      valueFmt: "${:,.0f}B",
      centerLabel: "Total AUM",
      centerValue: "$4.2B",
      innerRadiusRatio: -0,
      slices: [s0, false, null, s1, undefined],
    });
    assertNoUndefinedOwnProperties(donutSpec);
    expect(Object.keys(donutSpec)).toEqual([
      "type",
      "slices",
      "innerRadiusRatio",
      "centerValue",
      "centerLabel",
      "valueFmt",
      "percentFmt",
      "sliceLabels",
      "labelPlacement",
      "legendLoc",
      "legendNcol",
    ]);
    expect(Object.is(donutSpec.innerRadiusRatio, 0)).toBe(true);
    expect(donutSpec.slices).toEqual([s0, s1]);

    // Minimal pie & donut omit optional properties cleanly.
    const minimalPie = pie({ slices: [s2] });
    expect(Object.keys(minimalPie)).toEqual(["type", "slices"]);
    const minimalDonut = donut({ slices: [s2] });
    expect(Object.keys(minimalDonut)).toEqual(["type", "slices"]);

    // Eager F10Error("INVALID_VALUE") checks with exact relative astPaths.
    expect(expectF10Error(() => pieSlice("A", Number.NaN), "INVALID_VALUE").astPath).toBe("value");
    expect(
      expectF10Error(() => pieSlice("A", Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(
        () => pie({ slices: [{ label: "A", value: Number.NEGATIVE_INFINITY }] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("slices[0].value");
    expect(
      expectF10Error(() => pie({ slices: [s2], legendNcol: 1e39 }), "INVALID_VALUE").astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(() => donut({ slices: [s2], innerRadiusRatio: Number.NaN }), "INVALID_VALUE")
        .astPath,
    ).toBe("innerRadiusRatio");
    expect(
      expectF10Error(() => donut({ slices: [s2], innerRadiusRatio: 1e39 }), "INVALID_VALUE")
        .astPath,
    ).toBe("innerRadiusRatio");
    expect(
      expectF10Error(
        () => Reflect.apply(pie, undefined, [{ slices: "not-an-array" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("slices");
    expect(
      expectF10Error(() => Reflect.apply(donut, undefined, [{ slices: null }]), "INVALID_VALUE")
        .astPath,
    ).toBe("slices");

    const cyclicPie: { slices: unknown[] } = { slices: [] };
    cyclicPie.slices.push(cyclicPie);
    const pieCycleErr = expectF10Error(
      () => Reflect.apply(pie, undefined, [cyclicPie]),
      "INVALID_VALUE",
    );
    expect(pieCycleErr.astPath).toBe("slices[0]");
    expect(pieCycleErr.message).toMatch(/cyclic reference/);

    const sparseSlices: PieSliceSpec[] = [];
    sparseSlices[0] = s2;
    sparseSlices[2] = s0;
    expect(
      expectF10Error(() => chart({ type: "pie", slices: sparseSlices }), "INVALID_VALUE").astPath,
    ).toBe("spec.slices[1]");

    expect(chart(pieSpec, { label: "alloc-pie" })).toEqual({
      type: "chart",
      spec: pieSpec,
      label: "alloc-pie",
    });
    expect(chart(donutSpec, { label: "aum-donut" })).toEqual({
      type: "chart",
      spec: donutSpec,
      label: "aum-donut",
    });

    // Type-level parity checks.
    expectTypeOf(s0).toEqualTypeOf<PieSliceSpec>();
    expectTypeOf(pieSpec).toEqualTypeOf<PieSpec>();
    expectTypeOf(donutSpec).toEqualTypeOf<DonutSpec>();
    expectTypeOf<PieSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<DonutSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<PieLegendLoc>().toEqualTypeOf<"right" | "bottom" | "top" | "none">();
    expectTypeOf<SliceLabelMode>().toEqualTypeOf<
      "percent" | "value" | "nameAndPercent" | "nameAndValue" | "none"
    >();
    expectTypeOf<SliceLabelPlacement>().toEqualTypeOf<"auto" | "inside" | "outside">();
    expectTypeOf(pieSlice).parameter(2).toEqualTypeOf<PieSliceOptions | undefined>();
    expectTypeOf(pie).parameter(0).toEqualTypeOf<PieOptions>();
    expectTypeOf(donut).parameter(0).toEqualTypeOf<DonutOptions>();
  });

  it("constructs canonical categoryLine marks matching Rust DTO key order, normalizes -0, and rejects invalid indices eagerly", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.categoryLine).toBe(categoryLine);

    const cl = categoryLine(-0, {
      position: "start",
      label: "Launch",
      labelPlacement: "legend",
      color: "accent",
      lineStyle: "dotted",
    });
    assertNoUndefinedOwnProperties(cl);
    expect(Object.keys(cl)).toEqual([
      "type",
      "categoryIndex",
      "position",
      "label",
      "labelPlacement",
      "color",
      "lineStyle",
    ]);
    expect(Object.is(cl.categoryIndex, 0)).toBe(true);
    expect(cl).toEqual({
      type: "categoryLine",
      categoryIndex: 0,
      position: "start",
      label: "Launch",
      labelPlacement: "legend",
      color: "accent",
      lineStyle: "dotted",
    });

    const minCl = categoryLine(2);
    assertNoUndefinedOwnProperties(minCl);
    expect(Object.keys(minCl)).toEqual(["type", "categoryIndex"]);
    expect(minCl).toEqual({ type: "categoryLine", categoryIndex: 2 });

    const tb = timelineBars({
      categories: ["Q1", "Q2", "Q3"],
      values: [10, 20, 30],
      marks: [false, cl, null, minCl, undefined],
    });
    expect(tb.marks).toEqual([cl, minCl]);

    for (const badIndex of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 1e39]) {
      expect(expectF10Error(() => categoryLine(badIndex), "INVALID_VALUE").astPath).toBe(
        "categoryIndex",
      );
    }

    expectTypeOf(cl).toEqualTypeOf<CategoryLineMarkSpec>();
    expectTypeOf<CategoryLineMarkSpec>().toMatchTypeOf<ChartMarkSpec>();
    expectTypeOf<CategoryLinePosition>().toEqualTypeOf<"start" | "center" | "end">();
    expectTypeOf(categoryLine).parameter(1).toEqualTypeOf<CategoryLineOptions | undefined>();
  });
});

describe("C11 Scenario 9: areaSeries and stackedArea canonical builders", () => {
  it("constructs canonical areaSeries and stackedArea specs in Rust DTO key order with tuple yLim, Maybe compaction, -0 normalization, and export parity", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.areaSeries).toBe(areaSeries);
    expect(nodeRoot.stackedArea).toBe(stackedArea);

    const s0 = areaSeries("Core", [1e100, -0, 48], { color: "accent" });
    const s1 = areaSeries("Cloud", [12, 24, 36]);

    assertNoUndefinedOwnProperties(s0);
    assertNoUndefinedOwnProperties(s1);
    expect(Object.keys(s0)).toEqual(["name", "values", "color"]);
    expect(Object.keys(s1)).toEqual(["name", "values"]);
    expect(s0).toEqual({ name: "Core", values: [1e100, 0, 48], color: "accent" });
    expect(Object.is(s0.values[1], 0)).toBe(true);
    expect(Object.hasOwn(s1, "color")).toBe(false);

    const refMark = referenceLine(100, { label: "Plan" });
    // Out-of-order options produce exact Rust StackedAreaSpec field order + tuple yLim + Maybe compaction.
    const fullSpec = stackedArea({
      marks: [false, refMark, null, undefined],
      legendNcol: 2,
      legendLoc: "top",
      endLabels: "name",
      fillOpacity: -0,
      yLim: [-0, 2e100],
      valueFmt: "${:.0f}M",
      axisLabel: "ARR ($M)",
      forecastStart: -0,
      series: [false, s0, null, s1, undefined],
      categories: ["FY23", "FY24", "FY25E"],
    });
    assertNoUndefinedOwnProperties(fullSpec);
    expect(Object.keys(fullSpec)).toEqual([
      "type",
      "categories",
      "series",
      "forecastStart",
      "axisLabel",
      "valueFmt",
      "yLim",
      "fillOpacity",
      "endLabels",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);
    expect(fullSpec).toEqual({
      type: "stackedArea",
      categories: ["FY23", "FY24", "FY25E"],
      series: [s0, s1],
      forecastStart: 0,
      axisLabel: "ARR ($M)",
      valueFmt: "${:.0f}M",
      yLim: { min: 0, max: 2e100 },
      fillOpacity: 0,
      endLabels: "name",
      legendLoc: "top",
      legendNcol: 2,
      marks: [refMark],
    });
    expect(Object.is(fullSpec.forecastStart, 0)).toBe(true);
    expect(Object.is(fullSpec.yLim?.min, 0)).toBe(true);
    expect(Object.is(fullSpec.fillOpacity, 0)).toBe(true);

    // Minimal stackedArea omits optional properties cleanly (including empty compacted marks).
    const minimalSpec = stackedArea({
      categories: ["Q1", "Q2"],
      series: [s1],
      marks: [false, null, undefined],
    });
    assertNoUndefinedOwnProperties(minimalSpec);
    expect(Object.keys(minimalSpec)).toEqual(["type", "categories", "series"]);
    expect(Object.hasOwn(minimalSpec, "marks")).toBe(false);

    // Raw chart({ type: "stackedArea", ... }) accepts canonical specs and normalizes -0.
    const rawNode = chart(
      {
        type: "stackedArea",
        categories: ["Q1", "Q2"],
        series: [{ name: "Core", values: [-0, 40] }],
        fillOpacity: -0,
      },
      { label: "raw-area" },
    );
    expect(rawNode).toEqual({
      type: "chart",
      spec: {
        type: "stackedArea",
        categories: ["Q1", "Q2"],
        series: [{ name: "Core", values: [0, 40] }],
        fillOpacity: 0,
      },
      label: "raw-area",
    });

    // Eager F10Error("INVALID_VALUE") checks with exact relative astPaths.
    expect(expectF10Error(() => areaSeries("A", [1, Number.NaN]), "INVALID_VALUE").astPath).toBe(
      "values[1]",
    );
    expect(
      expectF10Error(() => areaSeries("A", [Number.POSITIVE_INFINITY]), "INVALID_VALUE").astPath,
    ).toBe("values[0]");
    expect(
      expectF10Error(
        () => stackedArea({ categories: ["Q1", "Q2"], series: [s1], yLim: [Number.NaN, 100] }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("yLim.min");
    expect(
      expectF10Error(
        () =>
          stackedArea({
            categories: ["Q1", "Q2"],
            series: [s1],
            yLim: { min: 0, max: Number.POSITIVE_INFINITY },
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("yLim.max");
    expect(
      expectF10Error(
        () => stackedArea({ categories: ["Q1", "Q2"], series: [s1], fillOpacity: Number.NaN }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("fillOpacity");
    expect(
      expectF10Error(
        () => stackedArea({ categories: ["Q1", "Q2"], series: [s1], fillOpacity: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("fillOpacity");
    expect(
      expectF10Error(
        () =>
          stackedArea({
            categories: ["Q1", "Q2"],
            series: [s1],
            forecastStart: Number.POSITIVE_INFINITY,
          }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("forecastStart");
    expect(
      expectF10Error(
        () => stackedArea({ categories: ["Q1", "Q2"], series: [s1], legendNcol: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () => Reflect.apply(stackedArea, undefined, [{ categories: "not-an-array", series: [s1] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("categories");
    expect(
      expectF10Error(
        () => Reflect.apply(stackedArea, undefined, [{ categories: ["Q1", "Q2"], series: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("series");

    const cyclicArea: { categories: string[]; series: unknown[] } = {
      categories: ["Q1", "Q2"],
      series: [],
    };
    cyclicArea.series.push(cyclicArea);
    const cycleErr = expectF10Error(
      () => Reflect.apply(stackedArea, undefined, [cyclicArea]),
      "INVALID_VALUE",
    );
    expect(cycleErr.astPath).toBe("series[0]");
    expect(cycleErr.message).toMatch(/cyclic reference/);

    // Type-level parity checks (`AreaSeriesSpec`/`AreaSeriesOptions` are strictly separate from
    // `BarSeriesSpec`/`BarSeriesOptions` and omit `valueLabels`).
    expectTypeOf(s0).toEqualTypeOf<AreaSeriesSpec>();
    expectTypeOf<AreaSeriesSpec>().toEqualTypeOf<{
      readonly name: string;
      readonly values: readonly number[];
      readonly color?: string;
    }>();
    expectTypeOf<AreaSeriesOptions>().toEqualTypeOf<{ readonly color?: string }>();
    expectTypeOf(fullSpec).toEqualTypeOf<StackedAreaSpec>();
    expectTypeOf<StackedAreaSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf(areaSeries).parameter(2).toEqualTypeOf<AreaSeriesOptions | undefined>();
    expectTypeOf(stackedArea).parameter(0).toEqualTypeOf<StackedAreaOptions>();
  });

  it("builds canonical sankey specs with Rust key order, Maybe compaction, f64 values, f32 fillOpacity, and cycle guards", () => {
    const n0 = sankeyNode("rev", "Revenue", { value: 1e100, color: "accent" });
    const n1 = sankeyNode("gp", "Gross Profit", { value: -0 });
    const n2 = sankeyNode("cogs", "COGS");
    assertNoUndefinedOwnProperties(n0);
    assertNoUndefinedOwnProperties(n1);
    assertNoUndefinedOwnProperties(n2);
    expect(Object.keys(n0)).toEqual(["id", "label", "color", "value"]);
    expect(n0).toEqual({ id: "rev", label: "Revenue", color: "accent", value: 1e100 });
    expect(Object.is(n1.value, 0)).toBe(true);
    expect(Object.keys(n2)).toEqual(["id", "label"]);

    const st0 = sankeyStage([false, n0, null, undefined], { label: "Inflow" });
    const st1 = sankeyStage([n1, undefined, n2, false]);
    assertNoUndefinedOwnProperties(st0);
    assertNoUndefinedOwnProperties(st1);
    expect(Object.keys(st0)).toEqual(["label", "nodes"]);
    expect(Object.keys(st1)).toEqual(["nodes"]);
    expect(st0).toEqual({ label: "Inflow", nodes: [n0] });
    expect(st1).toEqual({ nodes: [n1, n2] });

    const l0 = sankeyLink("rev", "gp", 7e99, { color: "#10b981" });
    const l1 = sankeyLink("rev", "cogs", -0);
    assertNoUndefinedOwnProperties(l0);
    assertNoUndefinedOwnProperties(l1);
    expect(Object.keys(l0)).toEqual(["source", "target", "value", "color"]);
    expect(Object.keys(l1)).toEqual(["source", "target", "value"]);
    expect(Object.is(l1.value, 0)).toBe(true);

    // Out-of-order options produce exact Rust SankeySpec field order.
    const fullSpec = sankey({
      fillOpacity: -0,
      linkColorMode: "target",
      nodeLabels: "nameValueAndPercent",
      percentFmt: "{:.1%}",
      valueFmt: "${:.0f}M",
      links: [null, l0, false, l1, undefined],
      stages: [undefined, st0, false, st1, null],
    });
    assertNoUndefinedOwnProperties(fullSpec);
    expect(Object.keys(fullSpec)).toEqual([
      "type",
      "stages",
      "links",
      "valueFmt",
      "percentFmt",
      "nodeLabels",
      "linkColorMode",
      "fillOpacity",
    ]);
    expect(fullSpec).toEqual({
      type: "sankey",
      stages: [st0, st1],
      links: [l0, l1],
      valueFmt: "${:.0f}M",
      percentFmt: "{:.1%}",
      nodeLabels: "nameValueAndPercent",
      linkColorMode: "target",
      fillOpacity: 0,
    });
    expect(Object.is(fullSpec.fillOpacity, 0)).toBe(true);

    // Minimal sankey omits optional keys cleanly.
    const minimalSpec = sankey({
      stages: [st1, st1],
      links: [l0],
    });
    assertNoUndefinedOwnProperties(minimalSpec);
    expect(Object.keys(minimalSpec)).toEqual(["type", "stages", "links"]);

    // Raw chart({ type: "sankey", ... }) normalizes -0 on node.value, link.value, and fillOpacity.
    const rawNode = chart(
      {
        type: "sankey",
        stages: [
          { nodes: [{ id: "a", label: "A", value: -0 }] },
          { label: "Out", nodes: [{ id: "b", label: "B" }] },
        ],
        links: [{ source: "a", target: "b", value: -0 }],
        fillOpacity: -0,
      },
      { label: "raw-sankey" },
    );
    expect(rawNode).toEqual({
      type: "chart",
      spec: {
        type: "sankey",
        stages: [
          { nodes: [{ id: "a", label: "A", value: 0 }] },
          { label: "Out", nodes: [{ id: "b", label: "B" }] },
        ],
        links: [{ source: "a", target: "b", value: 0 }],
        fillOpacity: 0,
      },
      label: "raw-sankey",
    });

    // Eager F10Error("INVALID_VALUE") checks with exact relative astPaths.
    expect(
      expectF10Error(() => sankeyNode("a", "A", { value: Number.NaN }), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => sankeyLink("a", "b", Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(
        () => sankey({ stages: [st0, st1], links: [l0], fillOpacity: 1e39 }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("fillOpacity");
    expect(
      expectF10Error(
        () => sankey({ stages: [st0, st1], links: [l0], fillOpacity: Number.NaN }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("fillOpacity");
    expect(
      expectF10Error(() => Reflect.apply(sankeyStage, undefined, ["not-an-array"]), "INVALID_VALUE")
        .astPath,
    ).toBe("nodes");
    expect(
      expectF10Error(
        () => Reflect.apply(sankey, undefined, [{ stages: "bad", links: [l0] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("stages");
    expect(
      expectF10Error(
        () => Reflect.apply(sankey, undefined, [{ stages: [st0, st1], links: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("links");

    const cyclicSankey: { stages: unknown[]; links: unknown[] } = { stages: [], links: [] };
    cyclicSankey.stages.push(cyclicSankey);
    const cycleErr = expectF10Error(
      () => Reflect.apply(sankey, undefined, [cyclicSankey]),
      "INVALID_VALUE",
    );
    expect(cycleErr.astPath).toBe("stages[0]");
    expect(cycleErr.message).toMatch(/cyclic reference/);

    // Type-level parity checks.
    expectTypeOf(n0).toEqualTypeOf<SankeyNodeSpec>();
    expectTypeOf(st0).toEqualTypeOf<SankeyStageSpec>();
    expectTypeOf(l0).toEqualTypeOf<SankeyLinkSpec>();
    expectTypeOf(fullSpec).toEqualTypeOf<SankeySpec>();
    expectTypeOf<SankeySpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<SankeyLinkColorMode>().toEqualTypeOf<"source" | "target" | "neutral">();
    expectTypeOf<SankeyNodeLabelMode>().toEqualTypeOf<
      "nameAndValue" | "nameAndPercent" | "nameValueAndPercent" | "name" | "none"
    >();
    expectTypeOf(sankeyNode).parameter(2).toEqualTypeOf<SankeyNodeOptions | undefined>();
    expectTypeOf(sankeyStage).parameter(1).toEqualTypeOf<SankeyStageOptions | undefined>();
    expectTypeOf(sankeyLink).parameter(3).toEqualTypeOf<SankeyLinkOptions | undefined>();
    expectTypeOf(sankey).parameter(0).toEqualTypeOf<SankeyOptions>();
  });

  it("builds canonical treemap and groupedTreemap specs with Rust key order, Maybe compaction, f64 values, cycle guards, and Node root parity", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.treemapItem).toBe(treemapItem);
    expect(nodeRoot.treemapGroup).toBe(treemapGroup);
    expect(nodeRoot.treemap).toBe(treemap);
    expect(nodeRoot.groupedTreemap).toBe(groupedTreemap);

    const i0 = treemapItem("US Equity", 1e100, { color: "accent" });
    const i1 = treemapItem("Bonds", -0);
    assertNoUndefinedOwnProperties(i0);
    assertNoUndefinedOwnProperties(i1);
    expect(Object.keys(i0)).toEqual(["label", "value", "color"]);
    expect(i0).toEqual({ label: "US Equity", value: 1e100, color: "accent" });
    expect(Object.keys(i1)).toEqual(["label", "value"]);
    expect(Object.is(i1.value, 0)).toBe(true);

    const g0 = treemapGroup("Tech", [false, i0, null, undefined], { color: "#2563eb" });
    const g1 = treemapGroup("Fixed Income", [undefined, i1, false]);
    assertNoUndefinedOwnProperties(g0);
    assertNoUndefinedOwnProperties(g1);
    expect(Object.keys(g0)).toEqual(["label", "items", "color"]);
    expect(Object.keys(g1)).toEqual(["label", "items"]);
    expect(g0).toEqual({ label: "Tech", items: [i0], color: "#2563eb" });
    expect(g1).toEqual({ label: "Fixed Income", items: [i1] });

    // Out-of-order options produce exact Rust TreemapSpec field order.
    const fullTm = treemap({
      legendNcol: -0,
      legendLoc: "bottom",
      tileLabels: "nameValueAndPercent",
      percentFmt: "{:.1%}",
      valueFmt: "${:,.0f}M",
      sort: "none",
      items: [null, i0, false, i1, undefined],
    });
    assertNoUndefinedOwnProperties(fullTm);
    expect(Object.keys(fullTm)).toEqual([
      "type",
      "items",
      "sort",
      "valueFmt",
      "percentFmt",
      "tileLabels",
      "legendLoc",
      "legendNcol",
    ]);
    expect(fullTm).toEqual({
      type: "treemap",
      items: [i0, i1],
      sort: "none",
      valueFmt: "${:,.0f}M",
      percentFmt: "{:.1%}",
      tileLabels: "nameValueAndPercent",
      legendLoc: "bottom",
      legendNcol: 0,
    });
    expect(Object.is(fullTm.legendNcol, 0)).toBe(true);

    // Out-of-order options produce exact Rust GroupedTreemapSpec field order.
    const fullGtm = groupedTreemap({
      legendNcol: 2,
      legendLoc: "right",
      groupLabels: "nameAndPercent",
      tileLabels: "nameAndValue",
      percentFmt: "{:.0%}",
      valueFmt: "${:.0f}M",
      sort: "descending",
      groups: [undefined, g0, null, g1, false],
    });
    assertNoUndefinedOwnProperties(fullGtm);
    expect(Object.keys(fullGtm)).toEqual([
      "type",
      "groups",
      "sort",
      "valueFmt",
      "percentFmt",
      "tileLabels",
      "groupLabels",
      "legendLoc",
      "legendNcol",
    ]);
    expect(fullGtm).toEqual({
      type: "groupedTreemap",
      groups: [g0, g1],
      sort: "descending",
      valueFmt: "${:.0f}M",
      percentFmt: "{:.0%}",
      tileLabels: "nameAndValue",
      groupLabels: "nameAndPercent",
      legendLoc: "right",
      legendNcol: 2,
    });

    // Minimal specs omit optional keys cleanly.
    const minTm = treemap({ items: [i0] });
    assertNoUndefinedOwnProperties(minTm);
    expect(Object.keys(minTm)).toEqual(["type", "items"]);

    const minGtm = groupedTreemap({ groups: [g0] });
    assertNoUndefinedOwnProperties(minGtm);
    expect(Object.keys(minGtm)).toEqual(["type", "groups"]);

    // Raw chart({ type: "treemap" | "groupedTreemap" }) normalizes -0 on values and legendNcol.
    const rawTm = chart(
      {
        type: "treemap",
        items: [{ label: "A", value: -0 }],
        legendNcol: -0,
      },
      { label: "raw-tm" },
    );
    expect(rawTm).toEqual({
      type: "chart",
      spec: {
        type: "treemap",
        items: [{ label: "A", value: 0 }],
        legendNcol: 0,
      },
      label: "raw-tm",
    });

    const rawGtm = chart(
      {
        type: "groupedTreemap",
        groups: [{ label: "G", items: [{ label: "A", value: -0 }] }],
        legendNcol: -0,
      },
      { label: "raw-gtm" },
    );
    expect(rawGtm).toEqual({
      type: "chart",
      spec: {
        type: "groupedTreemap",
        groups: [{ label: "G", items: [{ label: "A", value: 0 }] }],
        legendNcol: 0,
      },
      label: "raw-gtm",
    });

    // Eager F10Error("INVALID_VALUE") checks with exact relative astPaths.
    expect(expectF10Error(() => treemapItem("A", Number.NaN), "INVALID_VALUE").astPath).toBe(
      "value",
    );
    expect(
      expectF10Error(() => treemapItem("A", Number.POSITIVE_INFINITY), "INVALID_VALUE").astPath,
    ).toBe("value");
    expect(
      expectF10Error(() => treemap({ items: [i0], legendNcol: 1e39 }), "INVALID_VALUE").astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () => groupedTreemap({ groups: [g0], legendNcol: Number.NaN }),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("legendNcol");
    expect(
      expectF10Error(
        () => Reflect.apply(treemapGroup, undefined, ["G", "not-an-array"]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("items");
    expect(
      expectF10Error(() => Reflect.apply(treemap, undefined, [{ items: "bad" }]), "INVALID_VALUE")
        .astPath,
    ).toBe("items");
    expect(
      expectF10Error(
        () => Reflect.apply(groupedTreemap, undefined, [{ groups: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("groups");

    const cyclicTm: { items: unknown[] } = { items: [] };
    cyclicTm.items.push(cyclicTm);
    const tmCycleErr = expectF10Error(
      () => Reflect.apply(treemap, undefined, [cyclicTm]),
      "INVALID_VALUE",
    );
    expect(tmCycleErr.astPath).toBe("items[0]");
    expect(tmCycleErr.message).toMatch(/cyclic reference/);

    const cyclicGtm: { groups: unknown[] } = { groups: [] };
    cyclicGtm.groups.push(cyclicGtm);
    const gtmCycleErr = expectF10Error(
      () => Reflect.apply(groupedTreemap, undefined, [cyclicGtm]),
      "INVALID_VALUE",
    );
    expect(gtmCycleErr.astPath).toBe("groups[0]");
    expect(gtmCycleErr.message).toMatch(/cyclic reference/);

    // Type-level parity checks.
    expectTypeOf(i0).toEqualTypeOf<TreemapItemSpec>();
    expectTypeOf(g0).toEqualTypeOf<TreemapGroupSpec>();
    expectTypeOf(fullTm).toEqualTypeOf<TreemapSpec>();
    expectTypeOf(fullGtm).toEqualTypeOf<GroupedTreemapSpec>();
    expectTypeOf<TreemapSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<GroupedTreemapSpec>().toMatchTypeOf<ChartSpec>();
    expectTypeOf<TreemapSort>().toEqualTypeOf<"descending" | "none">();
    expectTypeOf<TreemapLabelMode>().toEqualTypeOf<
      "nameAndPercent" | "nameAndValue" | "nameValueAndPercent" | "name" | "none"
    >();
    expectTypeOf<TreemapLegendLoc>().toEqualTypeOf<"top" | "bottom" | "right" | "none">();
    expectTypeOf(treemapItem).parameter(2).toEqualTypeOf<TreemapItemOptions | undefined>();
    expectTypeOf(treemapGroup).parameter(2).toEqualTypeOf<TreemapGroupOptions | undefined>();
    expectTypeOf(treemap).parameter(0).toEqualTypeOf<TreemapOptions>();
    expectTypeOf(groupedTreemap).parameter(0).toEqualTypeOf<GroupedTreemapOptions>();
  });

  it("supports stackMode on stackedArea and categoryTickStep across all 6 vertical chart builders", () => {
    const sa = stackedArea({
      categories: ["FY24", "FY25"],
      series: [areaSeries("Core", [45, 33]), areaSeries("Cloud", [55, 70])],
      stackMode: "percent",
      categoryTickStep: 3,
    });
    expect(sa.stackMode).toBe("percent");
    expect(sa.categoryTickStep).toBe(3);
    assertNoUndefinedOwnProperties(sa);

    const tb = timelineBars({
      categories: ["Q1", "Q2", "Q3"],
      values: [10, 20, 30],
      categoryTickStep: -0,
    });
    expect(Object.is(tb.categoryTickStep, 0)).toBe(true);

    const stb = stackedTimelineBars({
      categories: ["Q1", "Q2", "Q3"],
      series: [barSeries("A", [10, 20, 30])],
      categoryTickStep: 2,
    });
    expect(stb.categoryTickStep).toBe(2);

    const gb = groupedBars({
      categories: ["Q1", "Q2", "Q3"],
      series: [barSeries("A", [10, 20, 30])],
      categoryTickStep: 2,
    });
    expect(gb.categoryTickStep).toBe(2);

    const msl = multiScenarioLines({
      categories: ["Q1", "Q2", "Q3"],
      series: [lineSeries("Base", [10, 20, 30])],
      categoryTickStep: 2,
    });
    expect(msl.categoryTickStep).toBe(2);

    const vb = varianceBridge({
      steps: [bridgeTotal("Start", 100), bridgeDelta("Price", 10), bridgeTotal("End", 110)],
      categoryTickStep: 2,
    });
    expect(vb.categoryTickStep).toBe(2);

    // Eager F10Error("INVALID_VALUE") on non-finite / f32-overflow categoryTickStep.
    for (const badStep of [Number.NaN, Number.POSITIVE_INFINITY, 1e39]) {
      expect(
        expectF10Error(
          () =>
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("A", [10, 20])],
              categoryTickStep: badStep,
            }),
          "INVALID_VALUE",
        ).astPath,
      ).toBe("categoryTickStep");
    }

    expectTypeOf<StackMode>().toEqualTypeOf<"absolute" | "percent">();
  });
});

describe("Strict unknown-key and plain-object/array validation across all chart builders and sub-specs", () => {
  it("rejects unknown keys (including type and undefined-valued keys) across all 18 chart presets, chart(), exhibit(), marks, and series/item builders", () => {
    const bs = barSeries("S", [1, 2]);
    const as0 = areaSeries("S", [1, 2]);
    const ls = lineSeries("S", [1, 2]);
    const ss = scatterSeries("S", [{ x: 1, y: 2 }]);
    const bbs = bubbleSeries("S", [{ x: 1, y: 2, size: 3 }]);
    const xls = xyLineSeries("S", [{ x: 0, y: 1 }]);
    const ff = footballFieldRange("DCF", 10, 20);
    const sl = pieSlice("A", 50);
    const sn1 = sankeyNode("a", "A");
    const sn2 = sankeyNode("b", "B");
    const st1 = sankeyStage([sn1]);
    const st2 = sankeyStage([sn2]);
    const slk = sankeyLink("a", "b", 10);
    const ti = treemapItem("A", 10);
    const tg = treemapGroup("G", [ti]);

    // All 18 preset builders forbid `type` and unknown keys (including undefined-valued unknown keys).
    const presetCalls: readonly (readonly [() => unknown, string])[] = [
      [invoke(timelineBars, { categories: ["A"], values: [1], type: "timelineBars" }), "type"],
      [invoke(timelineBars, { categories: ["A"], values: [1], bogus: 1 }), "bogus"],
      [
        invoke(stackedTimelineBars, {
          categories: ["A", "B"],
          series: [bs],
          type: "stackedTimelineBars",
        }),
        "type",
      ],
      [invoke(groupedBars, { categories: ["A", "B"], series: [bs], bogus: undefined }), "bogus"],
      [invoke(varianceBridge, { steps: [bridgeTotal("T", 10)], type: "varianceBridge" }), "type"],
      [
        invoke(multiScenarioLines, { categories: ["A", "B"], series: [ls], smooth: true }),
        "smooth",
      ],
      [
        invoke(stackedArea, {
          categories: ["A", "B"],
          series: [as0],
          curve: "smooth",
          normalize: true,
        }),
        "curve",
      ],
      [invoke(stackedArea, { categories: ["A", "B"], series: [as0], type: "stackedArea" }), "type"],
      [invoke(horizontalBars, { categories: ["A"], values: [1], yLim: [0, 10] }), "yLim"],
      [invoke(groupedHorizontalBars, { categories: ["A", "B"], series: [bs], extra: 1 }), "extra"],
      [invoke(stackedHorizontalBars, { categories: ["A", "B"], series: [bs], extra: 1 }), "extra"],
      [invoke(footballField, { ranges: [ff], type: "footballField" }), "type"],
      [invoke(scatter, { series: [ss], extra: 1 }), "extra"],
      [invoke(bubble, { series: [bbs], type: "bubble" }), "type"],
      [invoke(xyLines, { series: [xls], type: "xyLines" }), "type"],
      [invoke(xyLines, { series: [xls], gapMode: "connect" }), "gapMode"],
      [invoke(pie, { slices: [sl], marks: [] }), "marks"],
      [invoke(donut, { slices: [sl], type: "donut" }), "type"],
      [invoke(treemap, { items: [ti], marks: [] }), "marks"],
      [invoke(groupedTreemap, { groups: [tg], items: [] }), "items"],
      [invoke(sankey, { stages: [st1, st2], links: [slk], type: "sankey" }), "type"],
    ];
    for (const [fn, expectedPath] of presetCalls) {
      const err = expectInvalidValueAt(fn, expectedPath);
      expect(err.message).toContain("(expected one of:");
    }

    // chart() canonical tagged ChartSpec and ChartOptions / exhibit() options.
    const chartCases: readonly (readonly [() => unknown, string])[] = [
      [invoke(chart, { type: "treemap", items: [ti], marks: [] }), "spec.marks"],
      [
        invoke(chart, { type: "pie", slices: [sl], innerRadiusRatio: 0.5 }),
        "spec.innerRadiusRatio",
      ],
      [
        invoke(chart, { type: "sankey", stages: [st1, st2], links: [slk], legendLoc: "top" }),
        "spec.legendLoc",
      ],
      [
        invoke(chart, {
          type: "stackedArea",
          categories: ["A", "B"],
          series: [as0],
          curve: "smooth",
        }),
        "spec.curve",
      ],
      [invoke(chart, treemap({ items: [ti] }), { margin: 8 }), "margin"],
      [invoke(exhibit, { body: box(), margin: 8 }), "margin"],
    ];
    for (const [fn, expectedPath] of chartCases) {
      const err = expectInvalidValueAt(fn, expectedPath);
      expect(err.message).toContain("(expected one of:");
    }

    // All 14 categorical/XY mark builders + nested AxisLimitsSpec & LineOverlayAxisSpec.
    const markAndSubSpecCases: readonly (readonly [() => unknown, string])[] = [
      [invoke(referenceLine, 10, { value: 20 }), "value"],
      [invoke(categoryLine, 0, { type: "categoryLine" }), "type"],
      [invoke(valueBand, 0, 10, { span: {} }), "span"],
      [invoke(categoryBand, 0, 1, { extra: 1 }), "extra"],
      [invoke(pointMarker, { categoryIndex: 0, value: 1, type: "pointMarker" }), "type"],
      [invoke(callout, { categoryIndex: 0, value: 1, text: "hi", extra: 1 }), "extra"],
      [
        invoke(growthArrow, {
          startIndex: 0,
          endIndex: 1,
          startValue: 1,
          endValue: 2,
          label: "+100%",
          extra: 1,
        }),
        "extra",
      ],
      [
        invoke(lineOverlay, {
          type: "lineOverlay",
          values: [1, 2],
          axis: { type: "primary" },
        }),
        "type",
      ],
      [
        invoke(lineOverlay, {
          values: [1, 2],
          axis: { type: "primary", yLim: [0, 1] },
        }),
        "axis.yLim",
      ],
      [
        invoke(lineOverlay, {
          values: [1, 2],
          axis: { type: "secondary", extra: 1 },
        }),
        "axis.extra",
      ],
      [invoke(xReferenceLine, 1, { axis: "y" }), "axis"],
      [invoke(yReferenceLine, 1, { value: 2 }), "value"],
      [invoke(xBand, 0, 1, { extra: 1 }), "extra"],
      [invoke(yBand, 0, 1, { extra: undefined }), "extra"],
      [invoke(xyPointMarker, { x: 1, y: 2, type: "pointMarker" }), "type"],
      [invoke(xyCallout, { x: 1, y: 2, text: "hi", extra: 1 }), "extra"],
      [
        invoke(timelineBars, {
          categories: ["A"],
          values: [1],
          yLim: { min: 0, max: 10, extra: 1 },
        }),
        "yLim.extra",
      ],
      // Pre-spread positional options & nested item/point keys
      [invoke(barSeries, "S", [1], { name: "dup" }), "name"],
      [invoke(areaSeries, "S", [1], { values: [2] }), "values"],
      [invoke(lineSeries, "S", [1], { extra: 1 }), "extra"],
      [invoke(scatterSeries, "S", [{ x: 1, y: 2 }], { points: [] }), "points"],
      [invoke(scatterSeries, "S", [{ x: 1, y: 2, extra: 1 }]), "points[0].extra"],
      [invoke(bubbleSeries, "S", [{ x: 1, y: 2, size: 3 }], { shape: "circle" }), "shape"],
      [invoke(bubbleSeries, "S", [{ x: 1, y: 2, size: 3, extra: 1 }]), "points[0].extra"],
      [invoke(xyLineSeries, "S", [{ x: 0, y: 1 }], { shape: "circle" }), "shape"],
      [invoke(xyLineSeries, "S", [{ x: 0, y: 1, label: "no" }]), "points[0].label"],
      [invoke(footballFieldRange, "A", 1, 2, { low: 0 }), "low"],
      [invoke(pieSlice, "A", 1, { value: 2 }), "value"],
      [invoke(sankeyNode, "a", "A", { id: "dup" }), "id"],
      [invoke(sankeyStage, [sn1], { nodes: [] }), "nodes"],
      [invoke(sankeyLink, "a", "b", 1, { source: "dup" }), "source"],
      [invoke(treemapItem, "A", 1, { label: "dup" }), "label"],
      [invoke(treemapGroup, "G", [ti], { items: [] }), "items"],
    ];
    for (const [fn, expectedPath] of markAndSubSpecCases) {
      const err = expectInvalidValueAt(fn, expectedPath);
      expect(err.message).toContain("(expected one of:");
    }
  });

  it("rejects null and non-object top-level chart/mark/series inputs with F10Error INVALID_VALUE omitting astPath", () => {
    const validSpec = treemap({ items: [treemapItem("A", 1)] });
    const topLevelNullCalls: readonly (() => unknown)[] = [
      invoke(chart, validSpec, null),
      invoke(exhibit, null),
      invoke(stackedArea, undefined),
      invoke(timelineBars, null),
      invoke(pie, null),
      invoke(donut, null),
      invoke(treemap, null),
      invoke(groupedTreemap, null),
      invoke(sankey, null),
      invoke(lineOverlay, null),
      invoke(referenceLine, 1, null),
      invoke(categoryLine, 0, null),
      invoke(valueBand, 0, 1, null),
      invoke(categoryBand, 0, 1, null),
      invoke(pointMarker, null),
      invoke(callout, null),
      invoke(growthArrow, null),
      invoke(xReferenceLine, 1, null),
      invoke(yReferenceLine, 1, null),
      invoke(xBand, 0, 1, null),
      invoke(yBand, 0, 1, null),
      invoke(xyPointMarker, null),
      invoke(xyCallout, null),
      invoke(barSeries, "S", [1], null),
      invoke(areaSeries, "S", [1], null),
      invoke(lineSeries, "S", [1], null),
      invoke(scatterSeries, "S", [{ x: 1, y: 2 }], null),
      invoke(bubbleSeries, "S", [{ x: 1, y: 2, size: 3 }], null),
      invoke(footballFieldRange, "A", 1, 2, null),
      invoke(pieSlice, "A", 1, null),
      invoke(sankeyNode, "a", "A", null),
      invoke(sankeyStage, [sankeyNode("a", "A")], null),
      invoke(sankeyLink, "a", "b", 1, null),
      invoke(treemapItem, "A", 1, null),
      invoke(treemapGroup, "G", [treemapItem("A", 1)], null),
    ];
    for (const call of topLevelNullCalls) {
      const err = expectF10Error(call, "INVALID_VALUE");
      expect(Object.hasOwn(err, "astPath")).toBe(false);
    }
  });

  it("Scenario 9 (chart & exhibit): preserves unwrapped/wrapped id placement and rejects non-string id", () => {
    const spec = timelineBars({ categories: ["Q1", "Q2"], values: [10, 20] });

    // chart(spec, { id }) stays ChartNodeSpec (hasBoxWrapperOption ignores id).
    const leafChart = chart(spec, { id: "rev-chart", label: "Revenue" });
    expectTypeOf(leafChart).toEqualTypeOf<ChartNodeSpec>();
    expect(leafChart).toEqual({
      type: "chart",
      id: "rev-chart",
      spec,
      label: "Revenue",
    });
    assertNoUndefinedOwnProperties(leafChart);

    // chart(spec, { id, height }) wraps in BoxSpec carrying id and leaves inner ChartNodeSpec unnamed.
    const wrappedChart = chart(spec, { id: "rev-wrap", height: 180, label: "Revenue" });
    expect(wrappedChart).toEqual({
      type: "box",
      id: "rev-wrap",
      height: 180,
      label: "Revenue",
      child: { type: "chart", spec },
    });
    if (wrappedChart.type === "box" && wrappedChart.child !== undefined) {
      expect(Object.hasOwn(wrappedChart.child, "id")).toBe(false);
      expect(Object.hasOwn(wrappedChart.child, "label")).toBe(false);
    }

    // exhibit({ body, id }) stays StackSpec; exhibit({ body, id, height }) moves id to outer BoxSpec.
    const body = box({ height: 100 });
    const unwrappedExhibit = exhibit({ id: "ex-stack", body, label: "Ex 1" });
    expectTypeOf(unwrappedExhibit).toEqualTypeOf<StackSpec>();
    expect(unwrappedExhibit.type).toBe("stack");
    expect(unwrappedExhibit.id).toBe("ex-stack");
    expect(unwrappedExhibit.label).toBe("Ex 1");

    const wrappedExhibit = exhibit({ id: "ex-box", body, height: 220, label: "Ex 1" });
    expect(wrappedExhibit.type).toBe("box");
    expect(wrappedExhibit.id).toBe("ex-box");
    expect(wrappedExhibit.label).toBe("Ex 1");
    if (wrappedExhibit.type === "box" && wrappedExhibit.child !== undefined) {
      expect(wrappedExhibit.child.type).toBe("stack");
      expect(Object.hasOwn(wrappedExhibit.child, "id")).toBe(false);
      expect(Object.hasOwn(wrappedExhibit.child, "label")).toBe(false);
    }

    // Non-string id throws F10Error("INVALID_VALUE", { astPath: "id" }) in both unwrapped & wrapped forms.
    for (const badId of [42, null, false, {}]) {
      expectInvalidValueAt(invoke(chart, spec, { id: badId }), "id");
      expectInvalidValueAt(invoke(chart, spec, { id: badId, height: 180 }), "id");
      expectInvalidValueAt(invoke(exhibit, { body, id: badId }), "id");
      expectInvalidValueAt(invoke(exhibit, { body, id: badId, padding: 8 }), "id");
    }

    // Unknown property alongside id throws INVALID_VALUE.
    expectInvalidValueAt(invoke(chart, spec, { id: "ok", extra: 1 }), "extra");
    expectInvalidValueAt(invoke(exhibit, { body, id: "ok", extra: 1 }), "extra");
  });

  it("supports gapMode on multiScenarioLines and canonical chart(spec) with exact key order and rejects snake_case or lineOverlay gapMode", () => {
    expectTypeOf<LineGapMode>().toEqualTypeOf<"break" | "connect">();

    const s0 = lineSeries("Bridged", [null, 10, null, null, 25, null]);
    const omitted = multiScenarioLines({
      categories: ["C0", "C1", "C2", "C3", "C4", "C5"],
      series: [s0],
    });
    assertNoUndefinedOwnProperties(omitted);
    expect(Object.hasOwn(omitted, "gapMode")).toBe(false);

    const explicitBreak = multiScenarioLines({
      categories: ["C0", "C1", "C2", "C3", "C4", "C5"],
      series: [s0],
      gapMode: "break",
    });
    expect(explicitBreak.gapMode).toBe("break");

    const explicitConnect = multiScenarioLines({
      categories: ["C0", "C1", "C2", "C3", "C4", "C5"],
      series: [s0],
      forecastStart: 3,
      axisLabel: "Revenue",
      valueFmt: "{:.0f}",
      yLim: [0, 30],
      domainMode: "autoFit",
      gapMode: "connect",
      endLabels: "name",
      categoryTickStep: 2,
      legendLoc: "none",
      legendNcol: 1,
      marks: [referenceLine(15)],
    });
    assertNoUndefinedOwnProperties(explicitConnect);
    expect(explicitConnect.gapMode).toBe("connect");
    expect(Object.keys(explicitConnect)).toEqual([
      "type",
      "categories",
      "series",
      "forecastStart",
      "axisLabel",
      "valueFmt",
      "yLim",
      "domainMode",
      "gapMode",
      "endLabels",
      "categoryTickStep",
      "legendLoc",
      "legendNcol",
      "marks",
    ]);

    // Canonical chart(spec) preserves gapMode and exact key order (immediately before endLabels).
    const canonicalNode = chart({
      type: "multiScenarioLines",
      categories: ["C0", "C1", "C2"],
      series: [{ name: "Base", values: [10, null, 30] }],
      domainMode: "autoFit",
      gapMode: "connect",
      endLabels: "name",
    });
    expect(canonicalNode.spec.type).toBe("multiScenarioLines");
    if (canonicalNode.spec.type === "multiScenarioLines") {
      expect(canonicalNode.spec.gapMode).toBe("connect");
      expect(Object.keys(canonicalNode.spec)).toEqual([
        "type",
        "categories",
        "series",
        "domainMode",
        "gapMode",
        "endLabels",
      ]);
    }

    const canonicalOmitted = chart({
      type: "multiScenarioLines",
      categories: ["C0", "C1", "C2"],
      series: [{ name: "Base", values: [10, null, 30] }],
    });
    expect(Object.hasOwn(canonicalOmitted.spec, "gapMode")).toBe(false);

    // Rejects snake_case `gap_mode` on multiScenarioLines / chart(spec) and `gapMode` on lineOverlay.
    expectInvalidValueAt(
      invoke(multiScenarioLines, {
        categories: ["C0", "C1"],
        series: [lineSeries("Base", [10, 20])],
        gap_mode: "connect",
      }),
      "gap_mode",
    );
    expectInvalidValueAt(
      invoke(chart, {
        type: "multiScenarioLines",
        categories: ["C0", "C1"],
        series: [{ name: "Base", values: [10, 20] }],
        gap_mode: "connect",
      }),
      "spec.gap_mode",
    );
    expectInvalidValueAt(
      invoke(lineOverlay, {
        values: [10, null, 20],
        axis: { type: "primary" },
        gapMode: "connect",
      }),
      "gapMode",
    );
  });

  it("builds, normalizes, and strictly validates xyLineSeries() and xyLines()", () => {
    const s0 = xyLineSeries(
      "Vintage 24",
      [
        { x: -0, y: -0 },
        { x: 4, y: 0.14 },
        { x: 13, y: 0.31 },
        { x: 19, y: 0.42 },
      ],
      { color: "accent", lineStyle: "dashed", marker: "diamond" },
    );
    expect(Object.is(s0.points[0]?.x, 0)).toBe(true);
    expect(Object.is(s0.points[0]?.y, 0)).toBe(true);
    expect(s0).toEqual({
      name: "Vintage 24",
      points: [
        { x: 0, y: 0 },
        { x: 4, y: 0.14 },
        { x: 13, y: 0.31 },
        { x: 19, y: 0.42 },
      ],
      color: "accent",
      lineStyle: "dashed",
      marker: "diamond",
    });

    const built = xyLines({
      series: [s0, null, undefined],
      xAxisLabel: "Lag Months",
      yAxisLabel: "Loss Rate",
      xValueFmt: "{:.0f} mo",
      yValueFmt: "{:.1%}",
      xLim: [0, 20],
      yLim: [-0, 0.5],
      xDomainMode: "zeroAnchored",
      yDomainMode: "autoFit",
      endLabels: "name",
      legendLoc: "top",
      legendNcol: 2,
      marks: [xReferenceLine(12, { label: "1Y" }), yBand(0.1, 0.3), null],
    });
    expect(built.type).toBe("xyLines");
    expect(built.series).toHaveLength(1);
    expect(built.xLim).toEqual({ min: 0, max: 20 });
    expect(built.yLim).toEqual({ min: 0, max: 0.5 });
    expect(Object.is(built.yLim?.min, 0)).toBe(true);
    expect(built.endLabels).toBe("name");
    expect(built.marks).toHaveLength(2);

    // Canonical chart(spec) accepts xyLines and rejects categorical marks.
    const node = chart(built, { id: "lag-chart" });
    expect(node.type).toBe("chart");
    expect(node.spec).toEqual(built);

    expectInvalidValueAt(
      invoke(xyLines, {
        series: [s0],
        marks: [categoryLine(0)],
      }),
      "marks[0].type",
    );
    expectInvalidValueAt(invoke(xyLineSeries, "Bad", [{ x: Number.NaN, y: 1 }]), "points[0].x");
    expectInvalidValueAt(
      invoke(xyLineSeries, "Bad", [{ x: 1, y: Number.POSITIVE_INFINITY }]),
      "points[0].y",
    );
  });
});

describe("Editorial Tier 1a Scenario 9: Chrome, emphasis, markerPlacement, highlights, and bridge step color builders", () => {
  it("builds barHighlight(), bridgeTotal()/bridgeDelta() color, and emphasis/markerPlacement with canonical Rust DTO key order", () => {
    const rawIndices = [-0, 2];
    const hlLabeled = barHighlight(rawIndices, "accent", { label: "Shock" });
    rawIndices.push(9);
    assertNoUndefinedOwnProperties(hlLabeled);
    expect(hlLabeled).toEqual({ indices: [0, 2], color: "accent", label: "Shock" });
    expect(Object.is(hlLabeled.indices[0], 0)).toBe(true);
    expect(Object.keys(hlLabeled)).toEqual(["indices", "color", "label"]);

    const hlBare = barHighlight([1], "#E11D48");
    assertNoUndefinedOwnProperties(hlBare);
    expect(hlBare).toEqual({ indices: [1], color: "#E11D48" });
    expect(Object.hasOwn(hlBare, "label")).toBe(false);
    expect(Object.keys(hlBare)).toEqual(["indices", "color"]);

    expectInvalidValueAt(invoke(barHighlight, "not-array", "accent"), "indices");
    const sparseIndices: number[] = [];
    sparseIndices[0] = 0;
    sparseIndices[2] = 2;
    expectInvalidValueAt(() => barHighlight(sparseIndices, "accent"), "indices[1]");
    expectInvalidValueAt(() => barHighlight([0, Number.NaN], "accent"), "indices[1]");
    expectInvalidValueAt(() => barHighlight([1e39], "accent"), "indices[0]");
    expectInvalidValueAt(invoke(barHighlight, [0], "accent", { extra: true }), "extra");

    const stepTotal = bridgeTotal("Start", 100, { color: "ink" });
    const stepDelta = bridgeDelta("FX", -12, { color: "#E11D48" });
    const stepPlain = bridgeDelta("Volume", 18);
    assertNoUndefinedOwnProperties(stepTotal);
    assertNoUndefinedOwnProperties(stepDelta);
    assertNoUndefinedOwnProperties(stepPlain);
    expect(stepTotal).toEqual({ label: "Start", kind: "total", value: 100, color: "ink" });
    expect(Object.keys(stepTotal)).toEqual(["label", "kind", "value", "color"]);
    expect(stepDelta).toEqual({ label: "FX", kind: "delta", value: -12, color: "#E11D48" });
    expect(Object.hasOwn(stepPlain, "color")).toBe(false);
    expectInvalidValueAt(invoke(bridgeTotal, "S", 1, { extra: 1 }), "extra");
    expectInvalidValueAt(invoke(bridgeDelta, "D", 1, { extra: 1 }), "extra");

    const ls = lineSeries("Lead", [10, 20], {
      color: "accent",
      lineStyle: "solid",
      marker: "circle",
      emphasis: "primary",
      markerPlacement: "last",
    });
    expect(Object.keys(ls)).toEqual([
      "name",
      "values",
      "color",
      "lineStyle",
      "marker",
      "emphasis",
      "markerPlacement",
    ]);

    const xyls = xyLineSeries("Peer", [{ x: 0, y: 1 }], {
      color: "muted",
      lineStyle: "dashed",
      marker: "square",
      emphasis: "muted",
      markerPlacement: "endpoints",
    });
    expect(Object.keys(xyls)).toEqual([
      "name",
      "points",
      "color",
      "lineStyle",
      "marker",
      "emphasis",
      "markerPlacement",
    ]);

    const overlay = lineOverlay({
      values: [1, 2],
      axis: { type: "secondary", axisLabel: "Margin" },
      label: "EBIT %",
      color: "accent",
      lineStyle: "solid",
      marker: "diamond",
      emphasis: "primary",
      markerPlacement: "endpoints",
      showValues: true,
    });
    expect(Object.keys(overlay)).toEqual([
      "type",
      "values",
      "axis",
      "label",
      "color",
      "lineStyle",
      "marker",
      "emphasis",
      "markerPlacement",
      "showValues",
    ]);

    expectTypeOf<ChartVisibility>().toEqualTypeOf<"visible" | "hidden">();
    expectTypeOf<XyGridlinesMode>().toEqualTypeOf<"both" | "horizontal" | "vertical" | "none">();
    expectTypeOf<XyZeroBaselineMode>().toEqualTypeOf<"both" | "horizontal" | "vertical" | "none">();
    expectTypeOf<XyTickMarksMode>().toEqualTypeOf<"both" | "x" | "y" | "none">();
    expectTypeOf<XAxisPosition>().toEqualTypeOf<"bottom" | "top">();
    expectTypeOf<TickUnitMode>().toEqualTypeOf<"all" | "topOnly">();
    expectTypeOf<SeriesEmphasis>().toEqualTypeOf<"primary" | "secondary" | "muted">();
    expectTypeOf<MarkerPlacement>().toEqualTypeOf<"all" | "last" | "endpoints">();
    expectTypeOf<BarHighlightOptions>().toEqualTypeOf<{ readonly label?: string }>();
    expectTypeOf<BridgeStepOptions>().toEqualTypeOf<{
      readonly color?: string;
      readonly valueLabel?: string;
    }>();
    expectTypeOf<BarHighlightSpec>().toMatchTypeOf<{
      readonly indices: readonly number[];
      readonly color: string;
      readonly label?: string;
    }>();
    expectTypeOf<CartesianChromeOptions>().toMatchTypeOf<{
      readonly valueAxis?: ChartVisibility;
      readonly tickUnits?: TickUnitMode;
    }>();
    expectTypeOf<HorizontalCartesianChromeOptions>().toMatchTypeOf<
      CartesianChromeOptions & { readonly xAxisPosition?: XAxisPosition }
    >();
    expectTypeOf<XyChromeOptions>().toMatchTypeOf<{
      readonly xAxis?: ChartVisibility;
      readonly yAxis?: ChartVisibility;
      readonly xAxisPosition?: XAxisPosition;
      readonly tickUnits?: TickUnitMode;
    }>();
  });

  it("round-trips chrome and highlights across all 13 Cartesian/XY builders with exact Rust DTO key order and strict unknown-key rejections", () => {
    const verticalChrome: CartesianChromeOptions = {
      valueAxis: "hidden",
      gridlines: "hidden",
      axisSpine: "hidden",
      zeroBaseline: "hidden",
      tickMarks: "visible",
      tickUnits: "topOnly",
    };
    const horizontalChrome: HorizontalCartesianChromeOptions = {
      ...verticalChrome,
      xAxisPosition: "top",
    };
    const xyChrome: XyChromeOptions = {
      xAxis: "hidden",
      yAxis: "hidden",
      gridlines: "horizontal",
      xSpine: "hidden",
      ySpine: "hidden",
      zeroBaseline: "vertical",
      tickMarks: "both",
      xAxisPosition: "top",
      tickUnits: "topOnly",
    };

    // timelineBars compacts Maybe holes in highlights and omits empty highlights cleanly.
    const tb = timelineBars({
      categories: ["FY22", "FY23", "FY24"],
      values: [10, 20, 30],
      highlights: [false, null, barHighlight([1], "accent", { label: "Peak" }), undefined],
      legendLoc: "top",
      legendNcol: 2,
      ...verticalChrome,
      marks: [referenceLine(15)],
    });
    assertNoUndefinedOwnProperties(tb);
    expect(tb.highlights).toEqual([{ indices: [1], color: "accent", label: "Peak" }]);
    expect(Object.keys(tb)).toEqual([
      "type",
      "categories",
      "values",
      "highlights",
      "legendLoc",
      "legendNcol",
      "valueAxis",
      "gridlines",
      "axisSpine",
      "zeroBaseline",
      "tickMarks",
      "tickUnits",
      "marks",
    ]);
    const tbEmptyHl = timelineBars({
      categories: ["FY22"],
      values: [10],
      highlights: [false, null, undefined],
    });
    expect(Object.hasOwn(tbEmptyHl, "highlights")).toBe(false);

    // Remaining 5 vertical Cartesian presets preserve exact chrome order between legend and marks.
    const stb = stackedTimelineBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      legendLoc: "top",
      ...verticalChrome,
      marks: [referenceLine(5)],
    });
    const gb = groupedBars({
      categories: ["Q1"],
      series: [barSeries("A", [10])],
      legendLoc: "top",
      ...verticalChrome,
      marks: [referenceLine(5)],
    });
    const vb = varianceBridge({
      steps: [bridgeTotal("Start", 10), bridgeDelta("FX", 2, { color: "accent" })],
      legendLoc: "top",
      ...verticalChrome,
      marks: [referenceLine(5)],
    });
    const msl = multiScenarioLines({
      categories: ["Q1", "Q2"],
      series: [lineSeries("Lead", [1, 2], { emphasis: "primary", markerPlacement: "last" })],
      legendLoc: "top",
      ...verticalChrome,
      marks: [referenceLine(1)],
    });
    const sa = stackedArea({
      categories: ["Q1", "Q2"],
      series: [areaSeries("Core", [1, 2])],
      legendLoc: "top",
      ...verticalChrome,
      marks: [referenceLine(1)],
    });
    for (const spec of [stb, gb, vb, msl, sa]) {
      assertNoUndefinedOwnProperties(spec);
      expect(Object.keys(spec).slice(-8)).toEqual([
        "legendLoc",
        "valueAxis",
        "gridlines",
        "axisSpine",
        "zeroBaseline",
        "tickMarks",
        "tickUnits",
        "marks",
      ]);
      expect(chart(spec).spec).toEqual(spec);
    }

    // All 4 horizontal Cartesian presets place xAxisPosition immediately before tickUnits.
    const hb = horizontalBars({
      categories: ["A"],
      values: [10],
      legendLoc: "top",
      ...horizontalChrome,
      marks: [referenceLine(5)],
    });
    const ghb = groupedHorizontalBars({
      categories: ["A"],
      series: [barSeries("S", [10])],
      legendLoc: "top",
      ...horizontalChrome,
      marks: [referenceLine(5)],
    });
    const shb = stackedHorizontalBars({
      categories: ["A"],
      series: [barSeries("S", [10])],
      legendLoc: "top",
      ...horizontalChrome,
      marks: [referenceLine(5)],
    });
    const ff = footballField({
      ranges: [footballFieldRange("DCF", 10, 20)],
      legendLoc: "top",
      ...horizontalChrome,
      marks: [referenceLine(15)],
    });
    for (const spec of [hb, ghb, shb, ff]) {
      assertNoUndefinedOwnProperties(spec);
      expect(Object.keys(spec).slice(-9)).toEqual([
        "legendLoc",
        "valueAxis",
        "gridlines",
        "axisSpine",
        "zeroBaseline",
        "tickMarks",
        "xAxisPosition",
        "tickUnits",
        "marks",
      ]);
      expect(chart(spec).spec).toEqual(spec);
    }

    // All 3 XY presets preserve exact XY chrome field order between legend and marks.
    const sc = scatter({
      series: [scatterSeries("A", [{ x: 1, y: 2 }])],
      legendLoc: "top",
      ...xyChrome,
      marks: [yReferenceLine(1)],
    });
    const bb = bubble({
      series: [bubbleSeries("A", [{ x: 1, y: 2, size: 10 }])],
      legendLoc: "top",
      ...xyChrome,
      marks: [yReferenceLine(1)],
    });
    const xyl = xyLines({
      series: [
        xyLineSeries(
          "A",
          [
            { x: 0, y: 1 },
            { x: 1, y: 2 },
          ],
          { emphasis: "muted", markerPlacement: "endpoints" },
        ),
      ],
      legendLoc: "top",
      ...xyChrome,
      marks: [yReferenceLine(1)],
    });
    for (const spec of [sc, bb, xyl]) {
      assertNoUndefinedOwnProperties(spec);
      expect(Object.keys(spec).slice(-11)).toEqual([
        "legendLoc",
        "xAxis",
        "yAxis",
        "gridlines",
        "xSpine",
        "ySpine",
        "zeroBaseline",
        "tickMarks",
        "xAxisPosition",
        "tickUnits",
        "marks",
      ]);
      expect(chart(spec).spec).toEqual(spec);
    }

    // Reject xAxisPosition on all 6 vertical presets.
    expectInvalidValueAt(
      invoke(timelineBars, { categories: ["A"], values: [1], xAxisPosition: "top" }),
      "xAxisPosition",
    );
    expectInvalidValueAt(
      invoke(stackedTimelineBars, {
        categories: ["A"],
        series: [barSeries("S", [1])],
        xAxisPosition: "top",
      }),
      "xAxisPosition",
    );
    expectInvalidValueAt(
      invoke(groupedBars, {
        categories: ["A"],
        series: [barSeries("S", [1])],
        xAxisPosition: "top",
      }),
      "xAxisPosition",
    );
    expectInvalidValueAt(
      invoke(varianceBridge, { steps: [bridgeTotal("A", 1)], xAxisPosition: "top" }),
      "xAxisPosition",
    );
    expectInvalidValueAt(
      invoke(multiScenarioLines, {
        categories: ["A"],
        series: [lineSeries("S", [1])],
        xAxisPosition: "top",
      }),
      "xAxisPosition",
    );
    expectInvalidValueAt(
      invoke(stackedArea, {
        categories: ["A", "B"],
        series: [areaSeries("S", [1, 2])],
        xAxisPosition: "top",
      }),
      "xAxisPosition",
    );

    // Reject snake_case keys.
    expectInvalidValueAt(
      invoke(timelineBars, { categories: ["A"], values: [1], value_axis: "hidden" }),
      "value_axis",
    );
    expectInvalidValueAt(
      invoke(horizontalBars, { categories: ["A"], values: [1], x_axis_position: "top" }),
      "x_axis_position",
    );
    expectInvalidValueAt(
      invoke(lineSeries, "S", [1], { marker_placement: "last" }),
      "marker_placement",
    );

    // Reject chrome keys on all 5 non-Cartesian presets.
    expectInvalidValueAt(
      invoke(pie, { slices: [pieSlice("A", 1)], gridlines: "hidden" }),
      "gridlines",
    );
    expectInvalidValueAt(
      invoke(donut, { slices: [pieSlice("A", 1)], valueAxis: "hidden" }),
      "valueAxis",
    );
    expectInvalidValueAt(
      invoke(treemap, { items: [treemapItem("A", 1)], tickUnits: "topOnly" }),
      "tickUnits",
    );
    expectInvalidValueAt(
      invoke(groupedTreemap, {
        groups: [treemapGroup("G", [treemapItem("A", 1)])],
        axisSpine: "hidden",
      }),
      "axisSpine",
    );
    expectInvalidValueAt(
      invoke(sankey, {
        stages: [sankeyStage([sankeyNode("a", "A")]), sankeyStage([sankeyNode("b", "B")])],
        links: [sankeyLink("a", "b", 1)],
        gridlines: "hidden",
      }),
      "gridlines",
    );
  });

  it("supports Increment 2 (Tier 1b) inside-bar placements, label overrides, borderless/curved/pointer callouts, plain growthArrow, and AreaSeriesSpec split", () => {
    // Type-level parity on newly exported Increment 2 unions.
    expectTypeOf<ValueLabelPlacement>().toEqualTypeOf<"outside" | "insideCenter" | "insideEnd">();
    expectTypeOf<CalloutStyle>().toEqualTypeOf<"card" | "plain">();
    expectTypeOf<CalloutLeaderStyle>().toEqualTypeOf<"straight" | "curved">();
    expectTypeOf<CalloutPointer>().toEqualTypeOf<"none" | "anchor" | "label">();
    expectTypeOf<GrowthArrowStyle>().toEqualTypeOf<"pill" | "plain">();
    expectTypeOf<AreaSeriesSpec>().toEqualTypeOf<{
      readonly name: string;
      readonly values: readonly number[];
      readonly color?: string;
    }>();

    // 1. Bar builders: valueLabelPlacement + valueLabels + totalLabels + step valueLabel + marks.
    const tb = timelineBars({
      categories: ["FY22\nAct", "FY23\nAct"],
      values: [100, 125],
      valueLabelPlacement: "insideEnd",
      valueLabels: ["$100M\nBase", null],
      marks: [
        callout({
          categoryIndex: 1,
          value: 125,
          text: "Peak\nNote",
          style: "plain",
          leaderStyle: "curved",
          pointer: "anchor",
        }),
        growthArrow({
          startIndex: 0,
          endIndex: 1,
          startValue: 100,
          endValue: 125,
          label: "+25%",
          style: "plain",
        }),
      ],
    });
    assertNoUndefinedOwnProperties(tb);
    expect(tb).toEqual({
      type: "timelineBars",
      categories: ["FY22\nAct", "FY23\nAct"],
      values: [100, 125],
      valueLabelPlacement: "insideEnd",
      valueLabels: ["$100M\nBase", null],
      marks: [
        {
          type: "callout",
          categoryIndex: 1,
          value: 125,
          text: "Peak\nNote",
          style: "plain",
          leaderStyle: "curved",
          pointer: "anchor",
        },
        {
          type: "growthArrow",
          startIndex: 0,
          endIndex: 1,
          startValue: 100,
          endValue: 125,
          label: "+25%",
          style: "plain",
        },
      ],
    });

    const gb = groupedBars({
      categories: ["Q1", "Q2"],
      series: [barSeries("Core", [80, 95], { valueLabels: ["80\n(+5%)", null] })],
      valueLabelPlacement: "insideCenter",
    });
    expect(gb.valueLabelPlacement).toBe("insideCenter");
    expect(gb.series[0]?.valueLabels).toEqual(["80\n(+5%)", null]);

    const hb = horizontalBars({
      categories: ["North", "South"],
      values: [90, 70],
      valueLabelPlacement: "insideEnd",
      valueLabels: [null, "70\n(Lag)"],
    });
    expect(hb.valueLabelPlacement).toBe("insideEnd");
    expect(hb.valueLabels).toEqual([null, "70\n(Lag)"]);

    const ghb = groupedHorizontalBars({
      categories: ["North"],
      series: [barSeries("Core", [90], { valueLabels: ["90"] })],
      valueLabelPlacement: "insideCenter",
    });
    expect(ghb.valueLabelPlacement).toBe("insideCenter");
    expect(ghb.series[0]?.valueLabels).toEqual(["90"]);

    const vb = varianceBridge({
      steps: [
        bridgeTotal("Start", 100, { valueLabel: "$100M" }),
        bridgeDelta("Mix", 25, { color: "accent", valueLabel: "25\n(mix)" }),
      ],
      valueLabelPlacement: "insideCenter",
    });
    expect(vb.valueLabelPlacement).toBe("insideCenter");
    expect(vb.steps[0]?.valueLabel).toBe("$100M");
    expect(vb.steps[1]?.valueLabel).toBe("25\n(mix)");

    const stb = stackedTimelineBars({
      categories: ["Q1", "Q2"],
      series: [barSeries("Core", [60, 70], { valueLabels: ["60\n(60%)", null] })],
      totalLabels: ["60\nTot", null],
    });
    expect(stb.totalLabels).toEqual(["60\nTot", null]);

    const shb = stackedHorizontalBars({
      categories: ["A", "B"],
      series: [barSeries("Core", [60, 70], { valueLabels: [null, "70"] })],
      totalLabels: [null, "70\nNet"],
    });
    expect(shb.totalLabels).toEqual([null, "70\nNet"]);

    const xyCo = xyCallout({
      x: 10,
      y: 20,
      text: "Outlier\nPoint",
      style: "plain",
      leaderStyle: "curved",
      pointer: "label",
    });
    expect(xyCo).toEqual({
      type: "callout",
      x: 10,
      y: 20,
      text: "Outlier\nPoint",
      style: "plain",
      leaderStyle: "curved",
      pointer: "label",
    });

    // 2. areaSeries rejects valueLabels while stackedArea accepts AreaSeriesSpec cleanly.
    expectInvalidValueAt(
      invoke(areaSeries, "Base", [10, 20], { valueLabels: ["10", "20"] }),
      "valueLabels",
    );
    const sa = stackedArea({
      categories: ["Q1", "Q2"],
      series: [areaSeries("Base", [10, 20], { color: "accent" })],
    });
    expect(sa.series[0]).toEqual({ name: "Base", values: [10, 20], color: "accent" });

    // 3. Reject snake_case keys and sparse/invalid label override entries.
    expectInvalidValueAt(
      invoke(timelineBars, {
        categories: ["A"],
        values: [1],
        value_label_placement: "insideEnd",
      }),
      "value_label_placement",
    );
    expectInvalidValueAt(
      invoke(callout, { categoryIndex: 0, value: 1, text: "x", leader_style: "curved" }),
      "leader_style",
    );
    const sparseLabels: (string | null)[] = [];
    sparseLabels[0] = "ok";
    sparseLabels[2] = "gap";
    expectInvalidValueAt(
      () =>
        timelineBars({ categories: ["A", "B", "C"], values: [1, 2, 3], valueLabels: sparseLabels }),
      "valueLabels[1]",
    );
    expectInvalidValueAt(invoke(barSeries, "S", [1], { valueLabels: [123] }), "valueLabels[0]");
  });

  it("supports Increment 3 (Tier 2a) options in canonical order and rejects invalid/snake_case keys", () => {
    const stb = stackedTimelineBars({
      categories: ["FY22", "FY23"],
      series: [barSeries("Core", [60, 70])],
      endLabels: "nameAndValue",
    });
    expect(stb.endLabels).toBe("nameAndValue");

    const ff = footballField({
      ranges: [footballFieldRange("DCF", 20, 80, { midpoint: 50 })],
      style: "dumbbell",
      colorMode: "diverging",
    });
    expect(Object.keys(ff)).toEqual(["type", "ranges", "style", "colorMode"]);

    const gtm = groupedTreemap({
      groups: [treemapGroup("NA", [treemapItem("Cloud", 60), treemapItem("Ops", 40)])],
      tiling: "columns",
      tilePercentBase: "group",
      showGroupTotals: true,
    });
    expect(Object.keys(gtm)).toEqual([
      "type",
      "groups",
      "tiling",
      "tilePercentBase",
      "showGroupTotals",
    ]);

    const bub = bubble({
      series: [bubbleSeries("Peers", [{ x: 1, y: 2, size: 10 }])],
      sizeLegendLoc: "top",
      sizeLegendStyle: "nested",
    });
    expect(bub.sizeLegendStyle).toBe("nested");

    const msl = multiScenarioLines({
      categories: ["Q1", "Q2", "Q3"],
      series: [lineSeries("Base", [10, 30, 20])],
      interpolation: "smooth",
      marks: [
        lineOverlay({
          values: [5, 15, 25],
          axis: { type: "primary" },
          interpolation: "smooth",
        }),
      ],
    });
    expect(msl.interpolation).toBe("smooth");
    expect(msl.marks?.[0]?.type === "lineOverlay" && msl.marks[0].interpolation).toBe("smooth");

    const xy = xyLines({
      series: [
        xyLineSeries("Curve", [
          { x: 0, y: 1 },
          { x: 5, y: 8 },
          { x: 10, y: 3 },
        ]),
      ],
      interpolation: "smooth",
    });
    expect(xy.interpolation).toBe("smooth");

    // Reject snake_case and unsupported-preset keys.
    expectInvalidValueAt(
      invoke(stackedTimelineBars, {
        categories: ["Q1"],
        series: [barSeries("A", [1])],
        end_labels: "name",
      }),
      "end_labels",
    );
    expectInvalidValueAt(
      invoke(treemap, {
        items: [treemapItem("A", 1)],
        tiling: "columns",
      }),
      "tiling",
    );
    expectInvalidValueAt(
      invoke(treemap, {
        items: [treemapItem("A", 1)],
        tilePercentBase: "group",
      }),
      "tilePercentBase",
    );
    expectInvalidValueAt(
      invoke(bubble, {
        series: [bubbleSeries("S", [{ x: 1, y: 2, size: 3 }])],
        size_legend_style: "nested",
      }),
      "size_legend_style",
    );
    expectInvalidValueAt(
      invoke(stackedArea, {
        categories: ["Q1", "Q2"],
        series: [areaSeries("A", [1, 2])],
        interpolation: "smooth",
      }),
      "interpolation",
    );
  });

  it("supports Increment 4 (Tier 2b) xScale and yScale on XY presets in canonical order and rejects unsupported keys", () => {
    expectTypeOf<NumericScaleKind>().toEqualTypeOf<"linear" | "log10">();

    const sc = scatter({
      series: [scatterSeries("Peers", [{ x: 1, y: 10 }])],
      xDomainMode: "autoFit",
      yDomainMode: "autoFit",
      xScale: "log10",
      yScale: "linear",
    });
    expect(Object.keys(sc)).toEqual([
      "type",
      "series",
      "xDomainMode",
      "yDomainMode",
      "xScale",
      "yScale",
    ]);
    expect(sc.xScale).toBe("log10");
    expect(sc.yScale).toBe("linear");

    const scOmitted = scatter({
      series: [scatterSeries("Peers", [{ x: 1, y: 10 }])],
    });
    expect("xScale" in scOmitted).toBe(false);
    expect("yScale" in scOmitted).toBe(false);

    const bub = bubble({
      series: [bubbleSeries("Cohort", [{ x: 10, y: 20, size: 5 }])],
      xScale: "log10",
      yScale: "log10",
    });
    expect(Object.keys(bub)).toEqual(["type", "series", "xScale", "yScale"]);

    const xl = xyLines({
      series: [
        xyLineSeries("Ramp", [
          { x: 1, y: 10 },
          { x: 100, y: 1000 },
        ]),
      ],
      xScale: "log10",
      yScale: "log10",
      interpolation: "smooth",
    });
    expect(Object.keys(xl)).toEqual(["type", "series", "xScale", "yScale", "interpolation"]);

    // Reject snake_case keys on XY presets and xScale/yScale on categorical Cartesian presets.
    expectInvalidValueAt(
      invoke(scatter, {
        series: [scatterSeries("S", [{ x: 1, y: 2 }])],
        x_scale: "log10",
      }),
      "x_scale",
    );
    expectInvalidValueAt(
      invoke(bubble, {
        series: [bubbleSeries("B", [{ x: 1, y: 2, size: 3 }])],
        y_scale: "log10",
      }),
      "y_scale",
    );
    expectInvalidValueAt(
      invoke(xyLines, {
        series: [xyLineSeries("L", [{ x: 1, y: 2 }])],
        x_scale: "log10",
      }),
      "x_scale",
    );
    expectInvalidValueAt(
      invoke(timelineBars, {
        categories: ["Q1"],
        values: [10],
        xScale: "log10",
      }),
      "xScale",
    );
    expectInvalidValueAt(
      invoke(multiScenarioLines, {
        categories: ["Q1", "Q2"],
        series: [lineSeries("Base", [10, 20])],
        yScale: "log10",
      }),
      "yScale",
    );
  });

  it("supports style?: BarStyle on timelineBars and horizontalBars in canonical order and rejects unknown keys or out-of-scope presets", () => {
    expectTypeOf<BarStyle>().toEqualTypeOf<"bar" | "lollipop">();

    const tbDefault = timelineBars({ categories: ["Q1", "Q2"], values: [10, 20] });
    assertNoUndefinedOwnProperties(tbDefault);
    expect("style" in tbDefault).toBe(false);

    const tbLollipop = timelineBars({
      categories: ["Q1", "Q2"],
      values: [10, 20],
      style: "lollipop",
      forecastStart: 1,
      valueLabelPlacement: "outside",
    });
    assertNoUndefinedOwnProperties(tbLollipop);
    expect(tbLollipop.style).toBe("lollipop");
    expect(Object.keys(tbLollipop)).toEqual([
      "type",
      "categories",
      "values",
      "style",
      "forecastStart",
      "valueLabelPlacement",
    ]);

    const tbExplicitBar = timelineBars({
      categories: ["Q1"],
      values: [10],
      style: "bar",
    });
    expect(tbExplicitBar.style).toBe("bar");

    const hbDefault = horizontalBars({ categories: ["North", "South"], values: [40, -10] });
    assertNoUndefinedOwnProperties(hbDefault);
    expect("style" in hbDefault).toBe(false);

    const hbLollipop = horizontalBars({
      categories: ["North", "South"],
      values: [40, -10],
      style: "lollipop",
      colorMode: "bySign",
      valueLabelPlacement: "outside",
    });
    assertNoUndefinedOwnProperties(hbLollipop);
    expect(hbLollipop.style).toBe("lollipop");
    expect(Object.keys(hbLollipop)).toEqual([
      "type",
      "categories",
      "values",
      "style",
      "colorMode",
      "valueLabelPlacement",
    ]);

    // Unknown option keys on timelineBars / horizontalBars fail with INVALID_VALUE.
    expectInvalidValueAt(
      invoke(timelineBars, { categories: ["Q1"], values: [10], barStyle: "lollipop" }),
      "barStyle",
    );
    expectInvalidValueAt(
      invoke(horizontalBars, { categories: ["A"], values: [10], dotRadius: 4 }),
      "dotRadius",
    );

    // Out-of-scope multi-series bar presets and varianceBridge reject `style`.
    expectInvalidValueAt(
      invoke(groupedBars, {
        categories: ["Q1"],
        series: [barSeries("A", [10])],
        style: "lollipop",
      }),
      "style",
    );
    expectInvalidValueAt(
      invoke(stackedTimelineBars, {
        categories: ["Q1"],
        series: [barSeries("A", [10])],
        style: "lollipop",
      }),
      "style",
    );
    expectInvalidValueAt(
      invoke(groupedHorizontalBars, {
        categories: ["A"],
        series: [barSeries("S", [10])],
        style: "lollipop",
      }),
      "style",
    );
    expectInvalidValueAt(
      invoke(stackedHorizontalBars, {
        categories: ["A"],
        series: [barSeries("S", [10])],
        style: "lollipop",
      }),
      "style",
    );
    expectInvalidValueAt(
      invoke(varianceBridge, {
        steps: [bridgeTotal("Start", 10)],
        style: "lollipop",
      }),
      "style",
    );
  });
});
