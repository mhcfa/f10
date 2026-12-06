import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, expectTypeOf, it } from "vitest";

import {
  autoSlot,
  autoTrack,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  callout,
  categoryBand,
  chart,
  dashedBorder,
  dashMarker,
  discMarker,
  document,
  dottedBorder,
  doubleBorder,
  edges,
  emph,
  exhibit,
  F10Error,
  flex,
  footballField,
  footballFieldRange,
  fr,
  grid,
  gridItem,
  groupedBars,
  groupedHorizontalBars,
  horizontalBars,
  hRule,
  hSpacer,
  image,
  isF10Error,
  layer,
  layerItem,
  linearGradient,
  lineSeries,
  link,
  list,
  listItem,
  multiScenarioLines,
  noFill,
  numberMarker,
  PAGE_SIZES,
  page,
  pageNumber,
  pageRef,
  pageSize,
  pointMarker,
  pt,
  referenceLine,
  row,
  rule,
  serializeDocumentSpec,
  solidBorder,
  solidFill,
  spacer,
  span,
  spring,
  squareMarker,
  stack,
  stackedTimelineBars,
  strong,
  sup,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  textRun,
  theme,
  timelineBars,
  totalPages,
  valueBand,
  varianceBridge,
  vRule,
  vSpacer,
} from "../src/index.js";
import type {
  BandMarkSpec,
  BandOptions,
  BandSpanSpec,
  BarSeriesOptions,
  BarSeriesSpec,
  BoxSpec,
  BoxStrokeInput,
  BoxWrapperOptions,
  BridgeStepKind,
  CategoryBandSpanSpec,
  ChartBoxOptions,
  ChartLeafOptions,
  ChartMarkSpec,
  ChartNodeSpec,
  ChartOptions,
  MarkLabelPlacement,
  PointMarkerMarkSpec,
  PointMarkerOptions,
  ReferenceLineMarkSpec,
  ReferenceLineOptions,
  ValueBandSpanSpec,
  FootballFieldOptions,
  FootballFieldRangeOptions,
  FootballFieldRangeSpec,
  FootballFieldSpec,
  GroupedBarsOptions,
  GroupedBarsSpec,
  GroupedHorizontalBarsOptions,
  GroupedHorizontalBarsSpec,
  HorizontalBarsOptions,
  HorizontalBarsSpec,
  StackedTimelineBarsOptions,
  StackedTimelineBarsSpec,
  ChartSpec,
  ErrorCode,
  ExhibitBoxOptions,
  ExhibitOptions,
  ExhibitStackOptions,
  ImageBoxOptions,
  ImageLeafOptions,
  ImageOptions,
  ImageSpec,
  StackSpec,
  VarianceBridgeOptions,
  VarianceBridgeSpec,
  VarianceBridgeStepSpec,
} from "../src/index.js";

function assertNoUndefinedOwnProperties(value: unknown, path = "$"): void {
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i += 1) {
      assertNoUndefinedOwnProperties(value[i], `${path}[${i}]`);
    }
    return;
  }
  if (typeof value === "object" && value !== null) {
    for (const [key, entry] of Object.entries(value)) {
      expect(entry, `unexpected undefined property at ${path}.${key}`).not.toBeUndefined();
      assertNoUndefinedOwnProperties(entry, `${path}.${key}`);
    }
  }
}

function expectF10Error(fn: () => unknown, expectedCode: ErrorCode): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error("expected F10Error");
  }
  expect(caught.name).toBe("F10Error");
  expect(caught.code).toBe(expectedCode);
  expect(caught.message.length).toBeGreaterThan(0);
  return caught;
}

function forwardPhoto(key: string, options?: ImageOptions) {
  return image(key, options);
}

function forwardChart(spec: ChartSpec, options?: ChartOptions) {
  return chart(spec, options);
}

function forwardExhibit(options: ExhibitOptions) {
  return exhibit(options);
}

describe("Scenario 1: Canonical full-surface document authoring", () => {
  it("serializes a multi-page Pass-1-valid document exercising all 10 nodes and all 9 inline variants to exact canonical JSON", () => {
    const showOptional = false;
    const light = theme({
      colors: {
        bg: "#ffffff",
        surface: "#f8fafc",
        ink: "#111827",
        accent: "#2563eb",
        border: "#cbd5e1",
      },
      fonts: {
        sans: ["Instrument Sans"],
        mono: ["IBM Plex Mono"],
      },
      textStyles: {
        body: {
          fontRole: "sans",
          size: 10,
          weight: 400,
          leading: 14,
          color: "ink",
          strongWeight: 600,
          linkColor: "accent",
          linkUnderline: true,
        },
        mono: {
          fontRole: "mono",
          size: 9,
          weight: 400,
          leading: 13,
          color: "ink",
          tnum: true,
        },
      },
      tableStyles: {
        financial: {
          cellPadding: [4, 6],
          headerPadding: [6, 6],
          textStyle: "body",
          headerFill: "surface",
          topRule: solidBorder(1, "ink"),
          headerBottom: dashedBorder(0.75, "border"),
          rowRule: dottedBorder(0.5, "border"),
          totalBottom: doubleBorder(0.75, 1.5, "ink"),
        },
      },
    });

    const doc = document({
      metadata: {
        title: "Q4 Review",
        author: "Research Team",
        subject: "Quarterly Deck",
        keywords: ["finance", "q4"],
      },
      defaultPageSize: pageSize("16:9"),
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {
            id: "cover",
            bookmark: "Executive Cover",
            pageNumber: "i",
            fill: linearGradient({
              start: { x: 0, y: 0 },
              end: { x: 1, y: 1 },
              stops: [
                { offset: 0, color: "bg" },
                { offset: 1, color: "surface" },
              ],
            }),
          },
          layer({ label: "cover-layer" }, [
            showOptional && box({ fill: "accent" }),
            layerItem(
              { align: "stretch", valign: "stretch" },
              image("hero-photo", { fit: "cover", label: "bg-img" }),
            ),
            layerItem(
              { align: "start", valign: "end", inset: [24, 36] },
              stack({ gap: 8, align: "stretch", justify: "start", label: "hero-stack" }, [
                text(
                  "body",
                  [
                    textRun("Intro "),
                    strong("bold"),
                    emph(" italic"),
                    sup("1"),
                    link("https://example.com", " site"),
                    link("#details", " details"),
                    span(
                      {
                        fontRole: "mono",
                        size: 9,
                        weight: 500,
                        italic: true,
                        letterSpacing: -0.25,
                        color: "accent",
                        tnum: true,
                      },
                      " 42",
                    ),
                    " p.",
                    pageNumber(),
                    "/",
                    totalPages(),
                    " see ",
                    pageRef("details"),
                    false,
                    null,
                    undefined,
                  ],
                  { color: "ink", align: "start", label: "headline" },
                ),
                hRule({ weight: 1, color: "border", style: "solid", label: "divider" }),
                row({ gap: 12, valign: "center", justify: "space-between", label: "meta-row" }, [
                  autoSlot(text("mono", "LEFT")),
                  spring(1, "spacer-spring"),
                  flex(2, box({ padding: 8, fill: "surface" }, text("mono", "RIGHT"))),
                  box({ height: 12 }, vRule({ weight: 0.5, color: "border", style: "dashed" })),
                  null,
                ]),
              ]),
            ),
          ]),
        ),
        showOptional && page({ id: "skipped" }),
        page(
          {
            id: "details",
            size: pageSize("A4", "landscape"),
            theme: "light",
          },
          grid(
            {
              columns: [pt(220), fr(1)],
              rows: [autoTrack(), fr(1)],
              colGap: 16,
              rowGap: 12,
              align: "stretch",
              valign: "start",
              label: "details-grid",
            },
            [
              gridItem(
                { col: 0, row: 0 },
                list(
                  {
                    textStyle: "body",
                    color: "ink",
                    marker: discMarker(4),
                    markerColor: "accent",
                    markerTextStyle: "mono",
                    indent: 14,
                    subIndent: 12,
                    itemGap: 4,
                    label: "highlights",
                  },
                  [
                    "Plain item",
                    listItem(
                      [strong("Nested"), " parent"],
                      ["Sub-item", showOptional && "Omitted"],
                    ),
                    null,
                  ],
                ),
              ),
              gridItem(
                { col: 1, row: 0, colSpan: 1, rowSpan: 1 },
                table({
                  tableStyle: "financial",
                  label: "summary-table",
                  columns: [
                    tableColumn(autoTrack(), { align: "start" }),
                    tableColumn(pt(80), { align: "end", fill: "surface" }),
                    tableColumn(fr(1), { align: "center" }),
                  ],
                  headers: [
                    tableHeaderRow(
                      ["Metric", tableCell("FY24–FY25", { colSpan: 2, align: "center" })],
                      { fill: "surface" },
                    ),
                    false,
                  ],
                  rows: [
                    tableRow([tableCell("Revenue", { colSpan: 3 })], { kind: "section" }),
                    [
                      tableCell("Product", { indent: 8, fill: null }),
                      "1,200",
                      tableCell([strong("1,450")], {
                        fill: solidFill("#fef3c7"),
                        color: "ink",
                        textStyle: "mono",
                      }),
                    ],
                    tableRow(["Total", tableCell("1,200", { fill: null }), "1,450"], {
                      kind: "total",
                      fill: "surface",
                    }),
                    undefined,
                  ],
                }),
              ),
              gridItem(
                { col: 0, row: 1, colSpan: 2 },
                box(
                  {
                    padding: [8, 12],
                    stroke: { top: { weight: 1, color: "border", style: "dotted" } },
                    opacity: 0.9,
                    align: "center",
                    valign: "center",
                    theme: "light",
                  },
                  rule("horizontal", { weight: 0.5, color: "border", style: "dotted" }),
                ),
              ),
            ],
          ),
        ),
      ],
    });

    assertNoUndefinedOwnProperties(doc);

    const expectedCanonicalJson = {
      metadata: {
        title: "Q4 Review",
        author: "Research Team",
        subject: "Quarterly Deck",
        keywords: ["finance", "q4"],
      },
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        light: {
          colors: {
            bg: "#ffffff",
            surface: "#f8fafc",
            ink: "#111827",
            accent: "#2563eb",
            border: "#cbd5e1",
          },
          fonts: {
            sans: ["Instrument Sans"],
            mono: ["IBM Plex Mono"],
          },
          textStyles: {
            body: {
              fontRole: "sans",
              size: 10,
              weight: 400,
              leading: 14,
              color: "ink",
              strongWeight: 600,
              linkColor: "accent",
              linkUnderline: true,
            },
            mono: {
              fontRole: "mono",
              size: 9,
              weight: 400,
              leading: 13,
              color: "ink",
              tnum: true,
            },
          },
          tableStyles: {
            financial: {
              cellPadding: { top: 4, right: 6, bottom: 4, left: 6 },
              headerPadding: { top: 6, right: 6, bottom: 6, left: 6 },
              textStyle: "body",
              headerFill: { type: "solid", color: "surface" },
              topRule: { type: "solid", weight: 1, color: "ink" },
              headerBottom: { type: "dashed", weight: 0.75, color: "border" },
              rowRule: { type: "dotted", weight: 0.5, color: "border" },
              totalBottom: { type: "double", weight: 0.75, gap: 1.5, color: "ink" },
            },
          },
        },
      },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          id: "cover",
          fill: {
            type: "linearGradient",
            start: { x: 0, y: 0 },
            end: { x: 1, y: 1 },
            stops: [
              { offset: 0, color: "bg" },
              { offset: 1, color: "surface" },
            ],
          },
          pageNumber: "i",
          bookmark: "Executive Cover",
          root: {
            type: "layer",
            label: "cover-layer",
            children: [
              {
                align: "stretch",
                valign: "stretch",
                node: {
                  type: "image",
                  key: "hero-photo",
                  fit: "cover",
                  label: "bg-img",
                },
              },
              {
                align: "start",
                valign: "end",
                inset: { top: 24, right: 36, bottom: 24, left: 36 },
                node: {
                  type: "stack",
                  gap: 8,
                  align: "stretch",
                  justify: "start",
                  label: "hero-stack",
                  children: [
                    {
                      size: { type: "auto" },
                      node: {
                        type: "text",
                        textStyle: "body",
                        color: "ink",
                        align: "start",
                        label: "headline",
                        runs: [
                          { type: "text", text: "Intro " },
                          { type: "strong", runs: [{ type: "text", text: "bold" }] },
                          { type: "emph", runs: [{ type: "text", text: " italic" }] },
                          { type: "sup", runs: [{ type: "text", text: "1" }] },
                          {
                            type: "link",
                            href: "https://example.com",
                            runs: [{ type: "text", text: " site" }],
                          },
                          {
                            type: "link",
                            href: "#details",
                            runs: [{ type: "text", text: " details" }],
                          },
                          {
                            type: "span",
                            style: {
                              fontRole: "mono",
                              size: 9,
                              weight: 500,
                              italic: true,
                              letterSpacing: -0.25,
                              color: "accent",
                              tnum: true,
                            },
                            runs: [{ type: "text", text: " 42" }],
                          },
                          { type: "text", text: " p." },
                          { type: "pageNumber" },
                          { type: "text", text: "/" },
                          { type: "totalPages" },
                          { type: "text", text: " see " },
                          { type: "pageRef", targetId: "details" },
                        ],
                      },
                    },
                    {
                      size: { type: "auto" },
                      node: {
                        type: "rule",
                        direction: "horizontal",
                        weight: 1,
                        color: "border",
                        style: "solid",
                        label: "divider",
                      },
                    },
                    {
                      size: { type: "auto" },
                      node: {
                        type: "row",
                        gap: 12,
                        valign: "center",
                        justify: "space-between",
                        label: "meta-row",
                        children: [
                          {
                            size: { type: "auto" },
                            node: {
                              type: "text",
                              textStyle: "mono",
                              runs: [{ type: "text", text: "LEFT" }],
                            },
                          },
                          {
                            size: { type: "flex", weight: 1 },
                            node: {
                              type: "box",
                              label: "spacer-spring",
                            },
                          },
                          {
                            size: { type: "flex", weight: 2 },
                            node: {
                              type: "box",
                              padding: { top: 8, right: 8, bottom: 8, left: 8 },
                              fill: { type: "solid", color: "surface" },
                              child: {
                                type: "text",
                                textStyle: "mono",
                                runs: [{ type: "text", text: "RIGHT" }],
                              },
                            },
                          },
                          {
                            size: { type: "auto" },
                            node: {
                              type: "box",
                              height: 12,
                              child: {
                                type: "rule",
                                direction: "vertical",
                                weight: 0.5,
                                color: "border",
                                style: "dashed",
                              },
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
        {
          type: "page",
          id: "details",
          size: { width: 841.89, height: 595.28 },
          theme: "light",
          root: {
            type: "grid",
            columns: [
              { type: "pt", value: 220 },
              { type: "fr", weight: 1 },
            ],
            rows: [{ type: "auto" }, { type: "fr", weight: 1 }],
            colGap: 16,
            rowGap: 12,
            align: "stretch",
            valign: "start",
            label: "details-grid",
            children: [
              {
                col: 0,
                row: 0,
                node: {
                  type: "list",
                  textStyle: "body",
                  color: "ink",
                  marker: { type: "disc", size: 4 },
                  markerColor: "accent",
                  markerTextStyle: "mono",
                  indent: 14,
                  subIndent: 12,
                  itemGap: 4,
                  label: "highlights",
                  items: [
                    { runs: [{ type: "text", text: "Plain item" }] },
                    {
                      runs: [
                        { type: "strong", runs: [{ type: "text", text: "Nested" }] },
                        { type: "text", text: " parent" },
                      ],
                      children: [{ runs: [{ type: "text", text: "Sub-item" }] }],
                    },
                  ],
                },
              },
              {
                col: 1,
                row: 0,
                colSpan: 1,
                rowSpan: 1,
                node: {
                  type: "table",
                  tableStyle: "financial",
                  label: "summary-table",
                  columns: [
                    { width: { type: "auto" }, align: "start" },
                    {
                      width: { type: "pt", value: 80 },
                      align: "end",
                      fill: { type: "solid", color: "surface" },
                    },
                    { width: { type: "fr", weight: 1 }, align: "center" },
                  ],
                  headers: [
                    {
                      fill: { type: "solid", color: "surface" },
                      cells: [
                        { runs: [{ type: "text", text: "Metric" }] },
                        {
                          colSpan: 2,
                          align: "center",
                          runs: [{ type: "text", text: "FY24–FY25" }],
                        },
                      ],
                    },
                  ],
                  rows: [
                    {
                      kind: "section",
                      cells: [{ colSpan: 3, runs: [{ type: "text", text: "Revenue" }] }],
                    },
                    {
                      cells: [
                        {
                          indent: 8,
                          fill: { type: "none" },
                          runs: [{ type: "text", text: "Product" }],
                        },
                        { runs: [{ type: "text", text: "1,200" }] },
                        {
                          fill: { type: "solid", color: "#fef3c7" },
                          color: "ink",
                          textStyle: "mono",
                          runs: [{ type: "strong", runs: [{ type: "text", text: "1,450" }] }],
                        },
                      ],
                    },
                    {
                      kind: "total",
                      fill: { type: "solid", color: "surface" },
                      cells: [
                        { runs: [{ type: "text", text: "Total" }] },
                        {
                          fill: { type: "none" },
                          runs: [{ type: "text", text: "1,200" }],
                        },
                        { runs: [{ type: "text", text: "1,450" }] },
                      ],
                    },
                  ],
                },
              },
              {
                col: 0,
                row: 1,
                colSpan: 2,
                node: {
                  type: "box",
                  padding: { top: 8, right: 12, bottom: 8, left: 12 },
                  stroke: {
                    top: { weight: 1, color: "border", style: "dotted" },
                  },
                  opacity: 0.9,
                  align: "center",
                  valign: "center",
                  theme: "light",
                  child: {
                    type: "rule",
                    direction: "horizontal",
                    weight: 0.5,
                    color: "border",
                    style: "dotted",
                  },
                },
              },
            ],
          },
        },
      ],
    };

    const json = serializeDocumentSpec(doc);
    expect(JSON.parse(json)).toEqual(expectedCanonicalJson);
  });

  it("emits span textStyle only when defined", () => {
    expect(span({ textStyle: "mono", color: "accent" }, "42")).toStrictEqual({
      type: "span",
      style: { textStyle: "mono", color: "accent" },
      runs: [{ type: "text", text: "42" }],
    });
    expect(span({ color: "accent" }, "42")).toStrictEqual({
      type: "span",
      style: { color: "accent" },
      runs: [{ type: "text", text: "42" }],
    });
  });
});

describe("Scenario 2: Ergonomic shorthand lowering", () => {
  it("lowers pageSize presets and portrait/landscape orientation swaps", () => {
    expect(PAGE_SIZES["16:9"]).toEqual({ width: 960, height: 540 });
    expect(pageSize("16:9")).toEqual({ width: 960, height: 540 });
    expect(pageSize("16:9", "landscape")).toEqual({ width: 960, height: 540 });
    expect(pageSize("16:9", "portrait")).toEqual({ width: 540, height: 960 });
    expect(pageSize("4:5")).toEqual({ width: 540, height: 675 });
    expect(pageSize("4:5", "landscape")).toEqual({ width: 675, height: 540 });
    expect(pageSize("A4")).toEqual({ width: 595.28, height: 841.89 });
    expect(pageSize("A4", "landscape")).toEqual({ width: 841.89, height: 595.28 });
    expect(pageSize("Letter")).toEqual({ width: 612, height: 792 });
    expect(pageSize("Letter", "landscape")).toEqual({ width: 792, height: 612 });
  });

  it("lowers edges, fill, uniform/per-side/empty box stroke, spacers, springs, flex, and grid shorthands", () => {
    const styledBox = box({
      padding: 12,
      fill: "surface",
      stroke: { weight: 1, color: "border" },
    });
    expect(styledBox).toEqual({
      type: "box",
      padding: { top: 12, right: 12, bottom: 12, left: 12 },
      fill: { type: "solid", color: "surface" },
      stroke: {
        top: { weight: 1, color: "border" },
        right: { weight: 1, color: "border" },
        bottom: { weight: 1, color: "border" },
        left: { weight: 1, color: "border" },
      },
    });
    expect(styledBox.stroke?.top).not.toBe(styledBox.stroke?.right);

    expect(edges([4, 8])).toEqual({ top: 4, right: 8, bottom: 4, left: 8 });
    expect(edges([1, 2, 3, 4])).toEqual({ top: 1, right: 2, bottom: 3, left: 4 });
    expect(edges({ top: 6, left: 10 })).toEqual({ top: 6, right: 0, bottom: 0, left: 10 });

    const emptyStrokeBox = box({ stroke: {} });
    expect(emptyStrokeBox).toEqual({ type: "box" });
    expect(Object.hasOwn(emptyStrokeBox, "stroke")).toBe(false);

    const g = grid({ cols: 3, gap: 12 }, [text("body", "A"), text("body", "B")]);
    expect(g).toEqual({
      type: "grid",
      columns: [
        { type: "fr", weight: 1 },
        { type: "fr", weight: 1 },
        { type: "fr", weight: 1 },
      ],
      colGap: 12,
      rowGap: 12,
      children: [
        { node: { type: "text", textStyle: "body", runs: [{ type: "text", text: "A" }] } },
        { node: { type: "text", textStyle: "body", runs: [{ type: "text", text: "B" }] } },
      ],
    });
    expect(Object.hasOwn(g, "cols")).toBe(false);
    expect(Object.hasOwn(g, "gap")).toBe(false);

    const gOverride = grid({ cols: 2, gap: 10, colGap: 20 });
    expect(gOverride.colGap).toBe(20);
    expect(gOverride.rowGap).toBe(10);

    expect(spacer({ height: 8 })).toEqual({ type: "box", height: 8 });
    expect(vSpacer(8, "v-gap")).toEqual({ type: "box", height: 8, label: "v-gap" });
    expect(hSpacer(16)).toEqual({ type: "box", width: 16 });
    expect(spring(2)).toEqual({ size: { type: "flex", weight: 2 }, node: { type: "box" } });
    expect(spring()).toEqual({ size: { type: "flex", weight: 1 }, node: { type: "box" } });

    const leaf = text("body", "hello");
    expect(flex(1, leaf)).toEqual({ size: { type: "flex", weight: 1 }, node: leaf });
    expect(autoSlot(leaf)).toEqual({ size: { type: "auto" }, node: leaf });

    // Markers & borders
    expect(squareMarker(5)).toEqual({ type: "square", size: 5 });
    expect(dashMarker(6, 1)).toEqual({ type: "dash", width: 6, thickness: 1 });
    expect(numberMarker()).toEqual({ type: "number" });
    expect(numberMarker({ start: 2, suffix: ")" })).toEqual({
      type: "number",
      start: 2,
      suffix: ")",
    });
    expect(noFill()).toEqual({ type: "none" });
  });

  it("preserves single InlineSpec items in list() symmetrically with tableCell()", () => {
    const bulletList = list(
      { textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12 },
      [strong("Bold bullet"), link("https://example.com", "Ref"), pageNumber()],
    );

    expect(bulletList).toEqual({
      type: "list",
      textStyle: "body",
      marker: { type: "disc", size: 4 },
      indent: 12,
      subIndent: 12,
      items: [
        { runs: [{ type: "strong", runs: [{ type: "text", text: "Bold bullet" }] }] },
        {
          runs: [
            {
              type: "link",
              href: "https://example.com",
              runs: [{ type: "text", text: "Ref" }],
            },
          ],
        },
        { runs: [{ type: "pageNumber" }] },
      ],
    });
  });

  it("lowers table cell string shorthands and fill: null without string-sniffing 'none'", () => {
    const tbl = table({
      tableStyle: "basic",
      columns: [tableColumn(autoTrack()), tableColumn(fr(1))],
      rows: [
        [tableCell("Cleared", { fill: null }), tableCell("Token named none", { fill: "none" })],
      ],
    });
    expect(tbl.rows?.[0]?.cells[0]).toEqual({
      fill: { type: "none" },
      runs: [{ type: "text", text: "Cleared" }],
    });
    expect(tbl.rows?.[0]?.cells[1]).toEqual({
      fill: { type: "solid", color: "none" },
      runs: [{ type: "text", text: "Token named none" }],
    });
    expect(Object.hasOwn(tbl, "headers")).toBe(false);
  });

  it("lowers image() as bare ImageSpec or BoxSpec wrapper with automatic clip when radius > 0", () => {
    expect(image("logo")).toEqual({ type: "image", key: "logo" });
    expect(image("logo", { fit: "contain", label: "brand" })).toEqual({
      type: "image",
      key: "logo",
      fit: "contain",
      label: "brand",
    });

    const hero = image("hero", {
      aspect: 16 / 9,
      radius: 8,
      fit: "cover",
      label: "hero-photo",
    });
    expect(hero).toEqual({
      type: "box",
      aspect: 16 / 9,
      radius: 8,
      clip: true,
      label: "hero-photo",
      child: {
        type: "image",
        key: "hero",
        fit: "cover",
      },
    });
    if (hero.type === "box" && hero.child?.type === "image") {
      expect(Object.hasOwn(hero.child, "label")).toBe(false);
    }

    const explicitUnclipped = image("hero", {
      aspect: 16 / 9,
      radius: 8,
      clip: false,
      fit: "cover",
      label: "hero-photo",
    });
    expect(explicitUnclipped).toEqual({
      type: "box",
      aspect: 16 / 9,
      radius: 8,
      clip: false,
      label: "hero-photo",
      child: {
        type: "image",
        key: "hero",
        fit: "cover",
      },
    });

    const zeroRadius = image("hero", { radius: 0 });
    expect(zeroRadius).toEqual({
      type: "box",
      radius: 0,
      child: { type: "image", key: "hero" },
    });
    expect(Object.hasOwn(zeroRadius, "clip")).toBe(false);

    // Soundness check: bare/leaf-only calls narrow to ImageSpec while typed or forwarded
    // ImageOptions variables resolve to ImageSpec | BoxSpec (never silently narrowed to ImageSpec).
    const bareLogo = image("logo");
    const leafOnlyLogo = image("logo", { fit: "contain", label: "brand" });
    const typedOpts: ImageOptions = { aspect: 16 / 9, radius: 8, fit: "cover", label: "hero" };
    const fromTypedOpts = image("hero", typedOpts);
    const forwarded = forwardPhoto("banner", { width: 300 });

    expectTypeOf(bareLogo).toEqualTypeOf<ImageSpec>();
    expectTypeOf(leafOnlyLogo).toEqualTypeOf<ImageSpec>();
    expectTypeOf(fromTypedOpts).toEqualTypeOf<ImageSpec | BoxSpec>();
    expectTypeOf(forwardPhoto).returns.toEqualTypeOf<ImageSpec | BoxSpec>();
    expectTypeOf<ImageOptions>().not.toMatchTypeOf<ImageLeafOptions>();

    expect(fromTypedOpts.type).toBe("box");
    expect(forwarded.type).toBe("box");
  });

  it("supports symmetric 1-arg / 2-arg container signatures with exact canonical outputs", () => {
    const a = text("body", "A");
    const expectedText = {
      type: "text",
      textStyle: "body",
      runs: [{ type: "text", text: "A" }],
    };

    const expectedStack = {
      type: "stack",
      children: [{ size: { type: "auto" }, node: expectedText }],
    };
    expect(stack([a, false, null, undefined])).toEqual(expectedStack);
    expect(stack({}, [a])).toEqual(expectedStack);

    const expectedRow = {
      type: "row",
      children: [{ size: { type: "auto" }, node: expectedText }],
    };
    expect(row([a, false])).toEqual(expectedRow);
    expect(row({}, [a])).toEqual(expectedRow);

    const expectedLayer = {
      type: "layer",
      children: [{ node: expectedText }],
    };
    expect(layer([a, null])).toEqual(expectedLayer);
    expect(layer({}, [a])).toEqual(expectedLayer);
    expect(
      layer([
        { align: "end", valign: "center", inset: [12, 16], node: a },
        { inset: 8, node: a },
      ]),
    ).toEqual({
      type: "layer",
      children: [
        {
          align: "end",
          valign: "center",
          inset: { top: 12, right: 16, bottom: 12, left: 16 },
          node: expectedText,
        },
        {
          inset: { top: 8, right: 8, bottom: 8, left: 8 },
          node: expectedText,
        },
      ],
    });
    const badLayerInsetErr = expectF10Error(
      () => layer([{ inset: [12, Number.NaN], node: a }]),
      "INVALID_VALUE",
    );
    expect(badLayerInsetErr.astPath).toBe("children[0].inset.right");

    const expectedBox = { type: "box", child: expectedText };
    expect(box({ child: a })).toEqual(expectedBox);
    expect(box({}, a)).toEqual(expectedBox);

    const expectedPage = { type: "page", root: expectedText };
    expect(page({ root: a })).toEqual(expectedPage);
    expect(page({}, a)).toEqual(expectedPage);

    const expectedList = {
      type: "list",
      textStyle: "body",
      marker: { type: "disc", size: 4 },
      indent: 12,
      subIndent: 12,
      items: [{ runs: [{ type: "text", text: "X" }] }],
    };
    expect(
      list({ textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12, items: ["X"] }),
    ).toEqual(expectedList);
    expect(
      list({ textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12 }, ["X"]),
    ).toEqual(expectedList);
  });
});

describe("Scenario 3: Shorthand misuse & structural rejections", () => {
  it("rejects invalid grid cols/columns combinations and invalid cols counts", () => {
    expectF10Error(() => grid({ cols: 2, columns: [fr(1), fr(1)] }), "INVALID_GRID");
    expectF10Error(() => grid({}), "INVALID_GRID");
    expectF10Error(() => grid({ cols: 0 }), "INVALID_VALUE");
    expectF10Error(() => grid({ cols: -2 }), "INVALID_VALUE");
    expectF10Error(() => grid({ cols: 1.5 }), "INVALID_VALUE");
    expectF10Error(() => grid({ cols: Number.NaN }), "INVALID_VALUE");
    expectF10Error(() => grid({ cols: Number.POSITIVE_INFINITY }), "INVALID_VALUE");
    for (const hugeCols of [10_001, 2 ** 32, 1e20]) {
      const err = expectF10Error(() => grid({ cols: hugeCols }), "INVALID_VALUE");
      expect(err.astPath).toBe("cols");
    }
  });

  it("rejects mixed uniform/per-side and malformed box stroke side inputs", () => {
    const mixedStroke: BoxStrokeInput = {
      weight: 1,
      color: "border",
      top: { weight: 2, color: "ink" },
    };
    expectF10Error(() => box({ stroke: mixedStroke }), "INVALID_BOX_STROKE");

    const nullSideErr = expectF10Error(
      () => Reflect.apply(box, undefined, [{ stroke: { top: null } }]),
      "INVALID_BOX_STROKE",
    );
    expect(nullSideErr.astPath).toBe("stroke.top");

    const missingColorErr = expectF10Error(
      () => Reflect.apply(box, undefined, [{ stroke: { right: { weight: 1 } } }]),
      "INVALID_BOX_STROKE",
    );
    expect(missingColorErr.astPath).toBe("stroke.right");

    const unknownOnlyStrokeErr = expectF10Error(
      () => Reflect.apply(box, undefined, [{ stroke: { unknownKey: 1 } }]),
      "INVALID_BOX_STROKE",
    );
    expect(unknownOnlyStrokeErr.astPath).toBe("stroke");
  });

  it("rejects invalid SlotSizeSpec variants inside stack() and row()", () => {
    const invalidFlexChild = { size: { type: "pt", value: 100 }, node: box() };
    const stackErr = expectF10Error(
      () => Reflect.apply(stack, undefined, [[invalidFlexChild]]),
      "INVALID_VALUE",
    );
    expect(stackErr.astPath).toBe("children[0].size.type");
    expect(stackErr.message).toContain("pt");
    expect(stackErr.message).not.toContain("[object Object]");

    const rowErr = expectF10Error(
      () => Reflect.apply(row, undefined, [{ gap: 4 }, [invalidFlexChild]]),
      "INVALID_VALUE",
    );
    expect(rowErr.astPath).toBe("children[0].size.type");
    expect(rowErr.message).toContain("pt");
    expect(rowErr.message).not.toContain("[object Object]");
  });

  it("projects strictly width/height/label in spacer() even when given a wider BoxOptions object", () => {
    const widerOpts = {
      width: 10,
      height: 20,
      label: "gap",
      padding: 8,
      fill: "surface",
      child: box(),
    };
    const result = spacer(widerOpts);
    expect(result).toEqual({
      type: "box",
      width: 10,
      height: 20,
      label: "gap",
    });
    expect(Object.hasOwn(result, "padding")).toBe(false);
    expect(Object.hasOwn(result, "fill")).toBe(false);
    expect(Object.hasOwn(result, "child")).toBe(false);
  });

  it("rejects duplicate child/root/items arguments and empty spacer({})", () => {
    const leaf = text("body", "hi");
    expectF10Error(() => box({ child: leaf }, leaf), "INVALID_VALUE");
    expectF10Error(() => page({ root: leaf }, leaf), "INVALID_VALUE");
    expectF10Error(
      () =>
        list(
          { textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12, items: ["a"] },
          ["b"],
        ),
      "INVALID_VALUE",
    );
    expectF10Error(() => spacer({}), "INVALID_VALUE");
  });
});

describe("Scenario 5 (builders): Eager finite-number rejection and -0 normalization", () => {
  it("rejects NaN, ±Infinity, and f32 overflow eagerly in builders", () => {
    expectF10Error(() => box({ width: Number.NaN }), "INVALID_VALUE");
    expectF10Error(() => pt(Number.POSITIVE_INFINITY), "INVALID_VALUE");
    expectF10Error(() => fr(Number.NEGATIVE_INFINITY), "INVALID_VALUE");
    expectF10Error(() => spring(Number.POSITIVE_INFINITY), "INVALID_VALUE");
    expectF10Error(() => flex(1e39, box()), "INVALID_VALUE");
    expectF10Error(() => vSpacer(Number.NaN), "INVALID_VALUE");
    expectF10Error(
      () => hRule({ weight: Number.POSITIVE_INFINITY, color: "ink" }),
      "INVALID_VALUE",
    );
    expectF10Error(() => doubleBorder(1, Number.NaN, "ink"), "INVALID_VALUE");
    expectF10Error(() => discMarker(1e39), "INVALID_VALUE");
    expectF10Error(() => span({ size: 1e39 }, "big"), "INVALID_VALUE");
    const badGradStartErr = expectF10Error(
      () =>
        linearGradient({
          start: { x: Number.POSITIVE_INFINITY, y: 0 },
          end: { x: 1, y: 1 },
          stops: [
            { offset: 0, color: "bg" },
            { offset: 1, color: "ink" },
          ],
        }),
      "INVALID_VALUE",
    );
    expect(badGradStartErr.astPath).toBe("start.x");

    const badGradStopErr = expectF10Error(
      () =>
        linearGradient({
          start: { x: 0, y: 0 },
          end: { x: 1, y: 1 },
          stops: [
            { offset: 0, color: "bg" },
            { offset: Number.NaN, color: "ink" },
          ],
        }),
      "INVALID_VALUE",
    );
    expect(badGradStopErr.astPath).toBe("stops[1].offset");

    const badGradStopsArrayErr = expectF10Error(
      () =>
        Reflect.apply(linearGradient, undefined, [
          { start: { x: 0, y: 0 }, end: { x: 1, y: 1 }, stops: "not-an-array" },
        ]),
      "INVALID_VALUE",
    );
    expect(badGradStopsArrayErr.astPath).toBe("stops");

    const cyclicGrad: {
      start: { x: number; y: number };
      end: { x: number; y: number };
      stops: unknown[];
    } = {
      start: { x: 0, y: 0 },
      end: { x: 1, y: 1 },
      stops: [],
    };
    cyclicGrad.stops.push(cyclicGrad);
    const cyclicGradErr = expectF10Error(
      () => Reflect.apply(linearGradient, undefined, [cyclicGrad]),
      "INVALID_VALUE",
    );
    expect(cyclicGradErr.astPath).toBe("stops[0]");
  });

  it("normalizes -0 inputs to +0 inside builders", () => {
    const b = box({ padding: -0, radius: -0, opacity: -0 });
    expect(Object.is(b.padding?.top, 0)).toBe(true);
    expect(Object.is(b.radius, 0)).toBe(true);
    expect(Object.is(b.opacity, 0)).toBe(true);
    expect(Object.is(pt(-0).value, 0)).toBe(true);
  });
});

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
      expectF10Error(() => Reflect.apply(chart, undefined, [{ type: "pie" }]), "INVALID_VALUE")
        .astPath,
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
    expectTypeOf<BarSeriesOptions>().toEqualTypeOf<{ readonly color?: string }>();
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
    }>();
    expectTypeOf(footballField).parameter(0).toEqualTypeOf<FootballFieldOptions>();
  });
});

describe("Scenario 7: Pure browser-safe ESM boundary", () => {
  it("contains only local relative ESM imports (plus #f10-wasm strictly in runtime.ts) and zero node:* imports inside ts/src/", () => {
    const testsDir = dirname(fileURLToPath(import.meta.url));
    const srcDir = join(testsDir, "..", "src");
    const entries = readdirSync(srcDir).filter((name) => name.endsWith(".ts"));
    expect(entries.length).toBeGreaterThan(0);

    const staticSpecifierPattern = /\b(?:import|export)\b[^"']*?\bfrom\s+["']([^"']+)["']/g;
    const bareImportPattern = /\bimport\s+["']([^"']+)["']/g;

    for (const file of entries) {
      const content = readFileSync(join(srcDir, file), "utf8");
      const allowedSpecifier =
        file === "runtime.ts"
          ? /^(?:\.\/[a-zA-Z0-9_-]+\.js|#f10-wasm)$/
          : /^\.\/[a-zA-Z0-9_-]+\.js$/;
      for (const match of content.matchAll(staticSpecifierPattern)) {
        const specifier = match[1] ?? "";
        expect(specifier, `${file} has disallowed static import specifier`).toMatch(
          allowedSpecifier,
        );
      }
      for (const match of content.matchAll(bareImportPattern)) {
        const specifier = match[1] ?? "";
        expect(specifier, `${file} must not contain bare non-local imports`).toMatch(
          /^\.\/[a-zA-Z0-9_-]+\.js$/,
        );
      }
      expect(content, `${file} must not use dynamic import()`).not.toMatch(/\bimport\s*\(/);
      expect(content, `${file} must not use CommonJS require()`).not.toMatch(/\brequire\s*\(/);
      expect(content, `${file} must not reference Node Buffer`).not.toMatch(/\bBuffer\b/);
    }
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
      ["timelineBars", timelineBars],
      ["stackedTimelineBars", stackedTimelineBars],
      ["groupedBars", groupedBars],
      ["multiScenarioLines", multiScenarioLines],
      ["varianceBridge", varianceBridge],
      ["horizontalBars", horizontalBars],
      ["groupedHorizontalBars", groupedHorizontalBars],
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
      ["footballField", footballField, { ranges: [{ label: "A", low: 1, high: 2 }] }, "xLim"],
    ];
    for (const [name, fn, opts, limKey] of selfYLimCases) {
      opts[limKey] = opts;
      const err = expectF10Error(() => Reflect.apply(fn, undefined, [opts]), "INVALID_VALUE");
      expect(err.astPath, `${name}.${limKey}`).toBe(limKey);
      expect(err.message, `${name}.${limKey}`).toMatch(/cyclic reference/);
    }
  });
});
