import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, expectTypeOf, it } from "vitest";

import {
  assertFiniteDocumentSpec,
  autoSlot,
  autoTrack,
  box,
  bus,
  busBranch,
  chart,
  connectorLabel,
  corridorRoute,
  dashedBorder,
  dashMarker,
  diagram,
  discMarker,
  document,
  dottedBorder,
  doubleBorder,
  edge,
  edges,
  elbowRoute,
  emph,
  exhibit,
  flex,
  fr,
  grid,
  gridItem,
  hRule,
  hSpacer,
  image,
  layer,
  layerItem,
  linearGradient,
  link,
  list,
  listItem,
  noFill,
  numberMarker,
  offsetBend,
  page,
  PAGE_SIZES,
  pageNumber,
  pageRef,
  pageSize,
  port,
  pt,
  ratioBend,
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
  vRule,
  vSpacer,
} from "../src/index.js";
import type {
  ArrowHead,
  BoxSpec,
  BoxStrokeInput,
  ImageLeafOptions,
  ImageOptions,
  ImageSpec,
  RuleOptions,
  RuleSpec,
} from "../src/index.js";
import {
  assertNoUndefinedOwnProperties,
  expectF10Error,
  expectInvalidValueAt,
  invoke,
} from "./helpers/assertions.js";

function forwardPhoto(key: string, options?: ImageOptions) {
  return image(key, options);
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
        mono: ["JetBrains Mono"],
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
            mono: ["JetBrains Mono"],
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

  it("emits span textStyle only when defined and supports optional semantic span id", () => {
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
    expect(span({ id: "kpi-rev" }, "$1.13B")).toStrictEqual({
      type: "span",
      id: "kpi-rev",
      runs: [{ type: "text", text: "$1.13B" }],
    });
    expect(span({ id: "kpi-rev", color: "accent", weight: 700 }, "$1.13B")).toStrictEqual({
      type: "span",
      id: "kpi-rev",
      style: { color: "accent", weight: 700 },
      runs: [{ type: "text", text: "$1.13B" }],
    });
    expect(
      text("body", [{ type: "span", id: "raw-span", runs: [{ type: "text", text: "ok" }] }]),
    ).toStrictEqual({
      type: "text",
      textStyle: "body",
      runs: [{ type: "span", id: "raw-span", runs: [{ type: "text", text: "ok" }] }],
    });
    expectF10Error(invoke(span, { id: 123 }, "bad"), "INVALID_VALUE");
    expectF10Error(invoke(span, { unknownKey: true }, "bad"), "INVALID_VALUE");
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

  it("rejects mixed uniform/per-side, unknown own keys (even undefined), and malformed box stroke side inputs", () => {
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

    for (const badStroke of [
      { unknownKey: undefined },
      { weight: undefined },
      { color: undefined },
      { style: undefined },
      { weight: undefined, color: undefined },
      { weight: 1, color: "ink", extra: 1 },
      { weight: 1, color: "ink", extra: undefined },
      { weight: 1, color: "ink", top: undefined },
      { top: { weight: 1, color: "ink" }, extra: 1 },
      { top: { weight: 1, color: "ink" }, extra: undefined },
      { top: { weight: 1, color: "ink" }, weight: undefined },
    ]) {
      const err = expectF10Error(
        () => Reflect.apply(box, undefined, [{ stroke: badStroke }]),
        "INVALID_BOX_STROKE",
      );
      expect(err.astPath).toBe("stroke");
    }

    for (const badSide of [
      { weight: 1, color: "ink", extra: 1 },
      { weight: 1, color: "ink", extra: undefined },
    ]) {
      const err = expectF10Error(
        () => Reflect.apply(box, undefined, [{ stroke: { bottom: badSide } }]),
        "INVALID_BOX_STROKE",
      );
      expect(err.astPath).toBe("stroke.bottom");
    }

    // Valid optional own keys set to undefined remain allowed.
    expect(box({ stroke: { top: undefined, bottom: undefined } })).toEqual({ type: "box" });
    expect(box({ stroke: { weight: 1, color: "ink", style: undefined } })).toEqual({
      type: "box",
      stroke: {
        top: { weight: 1, color: "ink" },
        right: { weight: 1, color: "ink" },
        bottom: { weight: 1, color: "ink" },
        left: { weight: 1, color: "ink" },
      },
    });

    // Partial edges shorthands reject unknown own keys upfront.
    const badEdgesErr = expectF10Error(
      () => Reflect.apply(edges, undefined, [{ top: 4, botom: 4 }]),
      "INVALID_VALUE",
    );
    expect(badEdgesErr.astPath).toBe("edges.botom");
    const badUndefEdgesErr = expectF10Error(
      () => Reflect.apply(edges, undefined, [{ top: 4, extra: undefined }]),
      "INVALID_VALUE",
    );
    expect(badUndefEdgesErr.astPath).toBe("edges.extra");
  });

  it("rejects a second argument when stack(), row(), or layer() receives a children array first", () => {
    expectF10Error(() => Reflect.apply(stack, undefined, [[box()], [box()]]), "INVALID_VALUE");
    expectF10Error(() => Reflect.apply(row, undefined, [[box()], [box()]]), "INVALID_VALUE");
    expectF10Error(() => Reflect.apply(layer, undefined, [[box()], [box()]]), "INVALID_VALUE");
  });

  it("preserves canonical ThemeSpec validation in document() without lowering shorthands", () => {
    const validTheme = theme({
      colors: { ink: "#111827", surface: "#FFFFFF" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {
        basic: { cellPadding: 4, textStyle: "body" },
      },
    });
    const minimalPage = page({ root: text("body", "Hi") });

    const nanColorsErr = expectF10Error(
      () =>
        Reflect.apply(document, undefined, [
          {
            defaultPageSize: pageSize("16:9"),
            themes: {
              light: {
                ...validTheme,
                colors: { ...validTheme.colors, ink: Number.NaN },
              },
            },
            defaultTheme: "light",
            pages: [minimalPage],
          },
        ]),
      "INVALID_VALUE",
    );
    expect(nanColorsErr.astPath).toBe('themes["light"].colors["ink"]');

    const symbolFontsErr = expectF10Error(
      () =>
        Reflect.apply(document, undefined, [
          {
            defaultPageSize: pageSize("16:9"),
            themes: {
              light: {
                ...validTheme,
                fonts: { sans: [Symbol("bad")] },
              },
            },
            defaultTheme: "light",
            pages: [minimalPage],
          },
        ]),
      "INVALID_VALUE",
    );
    expect(symbolFontsErr.astPath).toBe('themes["light"].fonts["sans"][0]');

    const cyclicColors: Record<string, unknown> = { ink: "#111827" };
    cyclicColors["self"] = cyclicColors;
    const cyclicErr = expectF10Error(
      () =>
        Reflect.apply(document, undefined, [
          {
            defaultPageSize: pageSize("16:9"),
            themes: {
              light: {
                ...validTheme,
                colors: cyclicColors,
              },
            },
            defaultTheme: "light",
            pages: [minimalPage],
          },
        ]),
      "INVALID_VALUE",
    );
    expect(cyclicErr.astPath).toBe('themes["light"].colors["self"]');

    // Canonical ThemeSpec passed to document() must NOT silently lower shorthands.
    const rawShorthandDoc: unknown = Reflect.apply(document, undefined, [
      {
        defaultPageSize: pageSize("16:9"),
        themes: {
          light: {
            ...validTheme,
            tableStyles: {
              basic: {
                cellPadding: 4,
                textStyle: "body",
                headerFill: "surface",
              },
            },
          },
        },
        defaultTheme: "light",
        pages: [minimalPage],
      },
    ]);
    expect(rawShorthandDoc).toMatchObject({
      themes: {
        light: {
          tableStyles: {
            basic: {
              cellPadding: 4,
              headerFill: "surface",
            },
          },
        },
      },
    });

    for (const badKeywords of ["finance", 42, {}, null]) {
      const err = expectF10Error(
        () =>
          Reflect.apply(document, undefined, [
            {
              metadata: { keywords: badKeywords },
              defaultPageSize: pageSize("Letter"),
              themes: { light: validTheme },
              defaultTheme: "light",
              pages: [minimalPage],
            },
          ]),
        "INVALID_VALUE",
      );
      expect(err.astPath).toBe("metadata.keywords");
    }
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

  it("rejects extra BoxOptions keys on spacer() with F10Error INVALID_VALUE and expected-keys list", () => {
    const widerOpts = {
      width: 10,
      height: 20,
      label: "gap",
      padding: 8,
      fill: "surface",
      child: box(),
    };
    const err = expectInvalidValueAt(() => spacer(widerOpts), "padding");
    expect(err.message).toContain('unknown property "padding" in spacer');
    expect(err.message).toContain("(expected one of: id, width, height, label)");

    const fillErr = expectInvalidValueAt(
      () => Reflect.apply(spacer, undefined, [{ width: 10, fill: "surface" }]),
      "fill",
    );
    expect(fillErr.message).toContain("(expected one of: id, width, height, label)");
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

  it("formats hostile/symbol/null-prototype pageSize presets and orientations safely and rejects non-plain shorthand objects", () => {
    const hostileValues: readonly unknown[] = [
      Symbol("A4"),
      Object.create(null),
      {
        toString(): string {
          throw new Error("preset-boom");
        },
      },
      {
        [Symbol.toPrimitive](): string {
          throw new Error("prim-boom");
        },
      },
    ];
    for (const bad of hostileValues) {
      expectF10Error(() => Reflect.apply(pageSize, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(pageSize, undefined, ["A4", bad]), "INVALID_VALUE");
    }

    for (const nonPlain of [new Date(), new Map(), new Set(), /re/, new Uint8Array([1])]) {
      expectF10Error(() => Reflect.apply(edges, undefined, [nonPlain]), "INVALID_VALUE");
      expectF10Error(
        () => Reflect.apply(box, undefined, [{ stroke: nonPlain }]),
        "INVALID_BOX_STROKE",
      );
      expectF10Error(
        () => Reflect.apply(box, undefined, [{ stroke: { top: nonPlain } }]),
        "INVALID_BOX_STROKE",
      );
    }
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

  it("emits optional `color` and `textStyle` on `tableColumn` and raw `TableColumnInput` objects", () => {
    const plain = tableColumn(autoTrack(), { align: "start" });
    expect(plain).toEqual({ width: { type: "auto" }, align: "start" });
    expect(Object.hasOwn(plain, "color")).toBe(false);
    expect(Object.hasOwn(plain, "textStyle")).toBe(false);

    const styled = tableColumn(pt(72), {
      align: "end",
      fill: "surface",
      color: "primary",
      textStyle: "tblLabel",
    });
    expect(styled).toEqual({
      width: { type: "pt", value: 72 },
      align: "end",
      fill: { type: "solid", color: "surface" },
      color: "primary",
      textStyle: "tblLabel",
    });

    const tbl = table({
      tableStyle: "financial",
      columns: [
        styled,
        { width: fr(1), color: "#112233", textStyle: "mono" },
        { width: autoTrack(), color: undefined, textStyle: undefined },
      ],
      rows: [["a", "b", "c"]],
    });
    expect(tbl.columns[0]).toEqual(styled);
    expect(tbl.columns[1]).toEqual({
      width: { type: "fr", weight: 1 },
      color: "#112233",
      textStyle: "mono",
    });
    expect(tbl.columns[2]).toEqual({ width: { type: "auto" } });
    expect(Object.hasOwn(tbl.columns[2] ?? {}, "color")).toBe(false);
    expect(Object.hasOwn(tbl.columns[2] ?? {}, "textStyle")).toBe(false);
  });

  it("rejects unknown keys (including undefined-valued) across all core builders and nested sub-specs while keeping INVALID_BOX_STROKE and raw theme passthrough", () => {
    const validTheme = theme({
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: { body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" } },
    });
    const validDocInput = {
      defaultPageSize: { width: 100, height: 100 },
      themes: { light: validTheme },
      defaultTheme: "light",
      pages: [],
    };

    const cases: readonly (readonly [() => unknown, string])[] = [
      // Top-level & nested document/page/box/spacer
      [invoke(document, { ...validDocInput, extra: 1 }), "extra"],
      [invoke(document, { ...validDocInput, extra: undefined }), "extra"],
      [
        invoke(document, {
          ...validDocInput,
          defaultPageSize: { width: 100, height: 100, unit: "pt" },
        }),
        "defaultPageSize.unit",
      ],
      [
        invoke(document, { ...validDocInput, metadata: { title: "T", extra: 1 } }),
        "metadata.extra",
      ],
      [invoke(page, { margin: 12 }), "margin"],
      [invoke(page, { size: { width: 100, height: 100, dpi: 72 } }), "size.dpi"],
      [invoke(box, { margin: 12 }), "margin"],
      [invoke(box, { margin: undefined }), "margin"],
      [invoke(box, { "bad key": 1 }), '["bad key"]'],
      [invoke(spacer, { width: 10, fill: "surface" }), "fill"],

      // Containers, wrapper items, and tracks/slots
      [invoke(stack, { valign: "center" }, []), "valign"],
      [invoke(stack, [{ size: { type: "auto" }, node: box(), extra: 1 }]), "children[0].extra"],
      [
        invoke(stack, [{ size: { type: "auto", extra: 1 }, node: box() }]),
        "children[0].size.extra",
      ],
      [
        invoke(stack, [{ size: { type: "flex", weight: 1, extra: 1 }, node: box() }]),
        "children[0].size.extra",
      ],
      [invoke(row, { align: "center" }, []), "align"],
      [invoke(grid, { cols: 2, margin: 4 }), "margin"],
      [invoke(grid, { columns: [{ type: "pt", value: 50, extra: 1 }] }), "columns[0].extra"],
      [invoke(grid, { columns: [{ type: "fr", weight: 1, extra: 1 }] }), "columns[0].extra"],
      [invoke(grid, { cols: 2, rows: [{ type: "auto", extra: 1 }] }), "rows[0].extra"],
      [invoke(gridItem, { col: 0, row: 0, node: box() }, box()), "node"],
      [invoke(grid, { cols: 2 }, [{ col: 0, row: 0, node: box(), extra: 1 }]), "children[0].extra"],
      [invoke(layer, { gap: 4 }, []), "gap"],
      [invoke(layerItem, { align: "center", node: box() }, box()), "node"],
      [invoke(layer, [{ align: "center", node: box(), extra: 1 }]), "children[0].extra"],

      // Fills & linearGradient type split
      [
        invoke(linearGradient, {
          type: "linearGradient",
          start: { x: 0, y: 0 },
          end: { x: 1, y: 1 },
          stops: [
            { offset: 0, color: "ink" },
            { offset: 1, color: "ink" },
          ],
        }),
        "type",
      ],
      [
        invoke(linearGradient, {
          start: { x: 0, y: 0, z: 0 },
          end: { x: 1, y: 1 },
          stops: [
            { offset: 0, color: "ink" },
            { offset: 1, color: "ink" },
          ],
        }),
        "start.z",
      ],
      [
        invoke(linearGradient, {
          start: { x: 0, y: 0 },
          end: { x: 1, y: 1 },
          stops: [{ offset: 0, color: "ink", alpha: 1 }],
        }),
        "stops[0].alpha",
      ],
      [invoke(box, { fill: { type: "solid", color: "ink", extra: 1 } }), "fill.extra"],
      [
        invoke(box, {
          fill: {
            type: "linearGradient",
            start: { x: 0, y: 0 },
            end: { x: 1, y: 1 },
            stops: [],
            extra: 1,
          },
        }),
        "fill.extra",
      ],

      // Text, span, and all 9 InlineSpec variants
      [invoke(text, "body", "hi", { textStyle: "dup" }), "textStyle"],
      [invoke(span, { color: "ink", leading: 14 }, "hi"), "leading"],
      [
        invoke(text, "body", { type: "span", style: { leading: 14 }, runs: [] }),
        "runs[0].style.leading",
      ],
      [invoke(text, "body", { type: "text", text: "hi", extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "strong", runs: [], extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "emph", runs: [], extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "sup", runs: [], extra: 1 }), "runs[0].extra"],
      [
        invoke(text, "body", { type: "link", href: "https://x.test", runs: [], extra: 1 }),
        "runs[0].extra",
      ],
      [invoke(text, "body", { type: "span", style: {}, runs: [], extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "pageNumber", extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "totalPages", extra: 1 }), "runs[0].extra"],
      [invoke(text, "body", { type: "pageRef", targetId: "p1", extra: 1 }), "runs[0].extra"],

      // List, markers, and numberMarker type split
      [invoke(numberMarker, { type: "number", start: 1 }), "type"],
      [
        invoke(list, {
          textStyle: "body",
          marker: { type: "disc", size: 4, extra: 1 },
          indent: 12,
          subIndent: 12,
        }),
        "marker.extra",
      ],
      [
        invoke(list, {
          textStyle: "body",
          marker: { type: "square", size: 4, extra: 1 },
          indent: 12,
          subIndent: 12,
        }),
        "marker.extra",
      ],
      [
        invoke(list, {
          textStyle: "body",
          marker: { type: "dash", width: 6, thickness: 1, extra: 1 },
          indent: 12,
          subIndent: 12,
        }),
        "marker.extra",
      ],
      [
        invoke(list, {
          textStyle: "body",
          marker: { type: "number", start: 1, extra: 1 },
          indent: 12,
          subIndent: 12,
        }),
        "marker.extra",
      ],
      [
        invoke(list, {
          textStyle: "body",
          marker: discMarker(4),
          indent: 12,
          subIndent: 12,
          extra: 1,
        }),
        "extra",
      ],
      [
        invoke(list, { textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12 }, [
          { runs: "hi", extra: 1 },
        ]),
        "items[0].extra",
      ],

      // Table & pre-spread positional options
      [invoke(tableColumn, pt(50), { width: pt(60) }), "width"],
      [invoke(tableColumn, { type: "auto", extra: 1 }), "column.width.extra"],
      [invoke(tableCell, "hi", { runs: "dup" }), "runs"],
      [invoke(tableCell, "hi", { fill: { type: "none", extra: 1 } }), "cell.fill.extra"],
      [invoke(tableHeaderRow, ["A"], { cells: [] }), "cells"],
      [invoke(tableRow, ["A"], { cells: [] }), "cells"],
      [
        invoke(table, { tableStyle: "basic", columns: [tableColumn(autoTrack())], extra: 1 }),
        "extra",
      ],
      [
        invoke(table, {
          tableStyle: "basic",
          columns: [{ width: autoTrack(), extra: 1 }],
        }),
        "columns[0].extra",
      ],
      [
        invoke(table, {
          tableStyle: "basic",
          columns: [tableColumn(autoTrack())],
          headers: [{ cells: ["A"], extra: 1 }],
        }),
        "headers[0].extra",
      ],
      [
        invoke(table, {
          tableStyle: "basic",
          columns: [tableColumn(autoTrack())],
          rows: [{ cells: ["A"], extra: 1 }],
        }),
        "rows[0].extra",
      ],
      [
        invoke(table, {
          tableStyle: "basic",
          columns: [tableColumn(autoTrack())],
          rows: [[{ runs: "A", extra: 1 }]],
        }),
        "rows[0].cells[0].extra",
      ],

      // Image & rules
      [invoke(image, "hero", { key: "dup" }), "key"],
      [invoke(rule, "horizontal", { weight: 1, color: "ink", direction: "vertical" }), "direction"],
      [invoke(rule, "horizontal", { weight: 1, color: "ink", arrow: "triangle" }), "arrow"],
      [invoke(hRule, { weight: 1, color: "ink", extra: 1 }), "extra"],
      [invoke(hRule, { weight: 1, color: "ink", end_arrow: "triangle" }), "end_arrow"],
      [invoke(vRule, { weight: 1, color: "ink", extra: 1 }), "extra"],
      [invoke(vRule, { weight: 1, color: "ink", start_arrow: "triangle" }), "start_arrow"],
    ];

    for (const [fn, expectedPath] of cases) {
      const err = expectInvalidValueAt(fn, expectedPath);
      expect(err.message).toContain("(expected one of:");
    }

    // Known optional keys set to undefined remain valid no-ops.
    expect(box({ width: undefined, padding: undefined, fill: undefined })).toEqual({ type: "box" });

    // BoxStrokeInput continues throwing INVALID_BOX_STROKE.
    expectF10Error(
      invoke(box, { stroke: { weight: 1, color: "ink", extra: 1 } }),
      "INVALID_BOX_STROKE",
    );

    // document().themes[*] preserves unknown keys for Rust Pass 1 `deny_unknown_fields`.
    const rawThemeWithExtra = { ...validTheme, extraRawThemeKey: 123 };
    const docWithRawTheme = document({
      ...validDocInput,
      themes: { light: rawThemeWithExtra },
    });
    expect(serializeDocumentSpec(docWithRawTheme)).toContain('"extraRawThemeKey":123');
  });

  it("throws structured F10Error INVALID_VALUE (never raw TypeError or silent coercion) on missing or malformed objects and arrays", () => {
    // Nested invalid fields set exact field astPath.
    expectInvalidValueAt(
      invoke(document, { defaultTheme: "t", themes: {}, pages: [] }),
      "defaultPageSize",
    );
    expectInvalidValueAt(
      invoke(document, {
        defaultPageSize: { width: 100, height: 100 },
        defaultTheme: "t",
        themes: {},
        pages: [],
        metadata: 42,
      }),
      "metadata",
    );
    expectInvalidValueAt(
      invoke(document, {
        defaultPageSize: { width: 100, height: 100 },
        defaultTheme: "t",
        themes: null,
        pages: [],
      }),
      "themes",
    );
    expectInvalidValueAt(
      invoke(document, {
        defaultPageSize: { width: 100, height: 100 },
        defaultTheme: "t",
        themes: {},
        pages: null,
      }),
      "pages",
    );
    expectInvalidValueAt(invoke(page, { size: null }), "size");
    expectInvalidValueAt(invoke(grid, { columns: null }), "columns");
    expectInvalidValueAt(invoke(grid, { cols: 2, rows: null }), "rows");
    expectInvalidValueAt(invoke(grid, { cols: 2 }, null), "children");
    expectInvalidValueAt(invoke(stack, {}, null), "children");
    expectInvalidValueAt(invoke(row, {}, null), "children");
    expectInvalidValueAt(invoke(layer, {}, null), "children");
    expectInvalidValueAt(invoke(stack, [42]), "children[0]");
    expectInvalidValueAt(invoke(listItem, "a", null), "children");
    expectInvalidValueAt(
      invoke(list, {
        textStyle: "body",
        marker: discMarker(4),
        indent: 12,
        subIndent: 12,
        items: null,
      }),
      "items",
    );
    expectInvalidValueAt(
      invoke(list, { textStyle: "body", marker: discMarker(4), indent: 12, subIndent: 12 }, null),
      "items",
    );
    expectInvalidValueAt(invoke(table, { tableStyle: "t", columns: null }), "columns");
    expectInvalidValueAt(invoke(table, { tableStyle: "t", columns: [], headers: null }), "headers");
    expectInvalidValueAt(invoke(table, { tableStyle: "t", columns: [], rows: null }), "rows");
    expectInvalidValueAt(invoke(tableHeaderRow, null), "cells");
    expectInvalidValueAt(invoke(tableRow, null), "cells");

    // Top-level non-object calls omit astPath (`undefined`) and never silently return `{}`.
    const topLevelNonObjectCalls: readonly (() => unknown)[] = [
      invoke(document, null),
      invoke(page, null),
      invoke(box, null),
      invoke(spacer, null),
      invoke(stack, null),
      invoke(row, null),
      invoke(grid, null),
      invoke(gridItem, null, box()),
      invoke(layer, null),
      invoke(layerItem, null, box()),
      invoke(text, "body", "hi", null),
      invoke(list, null),
      invoke(table, null),
      invoke(tableColumn, pt(50), null),
      invoke(tableCell, "hi", null),
      invoke(tableHeaderRow, ["a"], null),
      invoke(tableRow, ["a"], null),
      invoke(image, "k", null),
      invoke(rule, "horizontal", null),
      invoke(hRule, null),
      invoke(vRule, null),
      invoke(linearGradient, null),
      invoke(numberMarker, null),
    ];
    for (const call of topLevelNonObjectCalls) {
      const err = expectF10Error(call, "INVALID_VALUE");
      expect(Object.hasOwn(err, "astPath")).toBe(false);
    }
  });

  it("emits canonical RuleSpec objects with startArrow/endArrow passthrough and exports ArrowHead", () => {
    expectTypeOf<ArrowHead>().toEqualTypeOf<"none" | "triangle">();
    expectTypeOf<RuleSpec["startArrow"]>().toEqualTypeOf<ArrowHead | undefined>();
    expectTypeOf<RuleSpec["endArrow"]>().toEqualTypeOf<ArrowHead | undefined>();
    expectTypeOf<RuleOptions["startArrow"]>().toEqualTypeOf<ArrowHead | undefined>();
    expectTypeOf<RuleOptions["endArrow"]>().toEqualTypeOf<ArrowHead | undefined>();

    const plain = hRule({ weight: 1.5, color: "ink" });
    expect(plain).toEqual({
      type: "rule",
      direction: "horizontal",
      weight: 1.5,
      color: "ink",
    });
    expect(Object.hasOwn(plain, "startArrow")).toBe(false);
    expect(Object.hasOwn(plain, "endArrow")).toBe(false);

    const explicitNone = rule("horizontal", {
      weight: 1.5,
      color: "ink",
      startArrow: "none",
      endArrow: "none",
    });
    expect(explicitNone).toEqual({
      type: "rule",
      direction: "horizontal",
      weight: 1.5,
      color: "ink",
      startArrow: "none",
      endArrow: "none",
    });

    const endOnly = hRule({
      weight: 1.5,
      color: "ink",
      style: "dashed",
      endArrow: "triangle",
      label: "flow-end",
    });
    expect(endOnly).toEqual({
      type: "rule",
      direction: "horizontal",
      weight: 1.5,
      color: "ink",
      style: "dashed",
      endArrow: "triangle",
      label: "flow-end",
    });
    expect(Object.hasOwn(endOnly, "startArrow")).toBe(false);

    const bothVertical = vRule({
      weight: 2,
      color: "accent",
      startArrow: "triangle",
      endArrow: "triangle",
    });
    expect(bothVertical).toEqual({
      type: "rule",
      direction: "vertical",
      weight: 2,
      color: "accent",
      startArrow: "triangle",
      endArrow: "triangle",
    });

    const omittedUndefined = hRule({
      weight: 1,
      color: "ink",
      startArrow: undefined,
      endArrow: undefined,
    });
    assertNoUndefinedOwnProperties(omittedUndefined);
    expect(Object.hasOwn(omittedUndefined, "startArrow")).toBe(false);
    expect(Object.hasOwn(omittedUndefined, "endArrow")).toBe(false);
  });

  it("Scenario 9: builds canonical diagram, edge, port, routes, bends, connectorLabel, box/image/chart/exhibit anchors, validates strictly, and walks finite f64 chart values", () => {
    // 1. Anchor support on box, image, chart, and exhibit wrappers.
    const anchoredBox = box({ anchor: "card-a", width: 80, height: 40 });
    expect(anchoredBox.anchor).toBe("card-a");

    const anchoredImg = image("logo", { anchor: "img-a", width: 60 });
    expect(anchoredImg.type).toBe("box");
    if (anchoredImg.type === "box") {
      expect(anchoredImg.anchor).toBe("img-a");
      expect(anchoredImg.child?.type).toBe("image");
    }

    const hugeF64 = 1e50;
    const anchoredChart = chart(timelineBars({ categories: ["Q1"], values: [hugeF64] }), {
      anchor: "chart-a",
      width: 120,
      height: 80,
    });
    expect(anchoredChart.type).toBe("box");
    if (anchoredChart.type === "box") {
      expect(anchoredChart.anchor).toBe("chart-a");
      expect(anchoredChart.child?.type).toBe("chart");
    }

    const anchoredExhibit = exhibit({
      anchor: "exh-a",
      title: text("body", "Rev"),
      body: box({ width: 100, height: 60 }),
    });
    expect(anchoredExhibit.type).toBe("box");
    if (anchoredExhibit.type === "box") {
      expect(anchoredExhibit.anchor).toBe("exh-a");
      expect(anchoredExhibit.child?.type).toBe("stack");
    }

    // 2. Ports, bends, routes, connectorLabel partial offset shorthands, single vs array/empty labels.
    expect(port("a", "right")).toEqual({ anchor: "a", side: "right" });
    expect(Object.hasOwn(port("a", "right"), "at")).toBe(false);
    expect(port("a", "left", -0)).toEqual({ anchor: "a", side: "left", at: 0 });
    expect(ratioBend(0.4)).toEqual({ type: "ratio", value: 0.4 });
    expect(offsetBend(12)).toEqual({ type: "offset", value: 12 });
    expect(elbowRoute()).toEqual({ type: "elbow" });
    expect(elbowRoute(ratioBend(0.3))).toEqual({
      type: "elbow",
      bend: { type: "ratio", value: 0.3 },
    });
    expect(corridorRoute(18)).toEqual({ type: "corridor", clearance: 18 });

    const lblX = connectorLabel({ offset: { x: 4 } }, text("body", "X"));
    expect(lblX).toEqual({ node: text("body", "X"), offset: { x: 4, y: 0 } });
    const lblY = connectorLabel({ at: 0.25, segment: 1, offset: { y: -6 } }, text("body", "Y"));
    expect(lblY).toEqual({
      node: text("body", "Y"),
      at: 0.25,
      segment: 1,
      offset: { x: 0, y: -6 },
    });
    assertNoUndefinedOwnProperties(lblX);
    assertNoUndefinedOwnProperties(lblY);

    const eSingleLabel = edge({
      from: port("card-a", "right"),
      to: port("chart-a", "left"),
      route: "straight",
      stroke: { weight: 1.5, color: "ink" },
      endArrow: "triangle",
      labels: text("body", "sync"),
    });
    expect(eSingleLabel).toEqual({
      type: "edge",
      from: { anchor: "card-a", side: "right" },
      to: { anchor: "chart-a", side: "left" },
      route: { type: "straight" },
      stroke: { weight: 1.5, color: "ink" },
      endArrow: "triangle",
      labels: [{ node: text("body", "sync") }],
    });
    assertNoUndefinedOwnProperties(eSingleLabel);

    const eEmptyLabels = edge({
      from: port("card-a", "right"),
      to: port("chart-a", "left"),
      route: "elbow",
      stroke: { weight: 1, color: "ink", style: "dashed" },
      labels: [false, null, undefined],
    });
    expect(Object.hasOwn(eEmptyLabels, "labels")).toBe(false);
    expect(eEmptyLabels.route).toEqual({ type: "elbow" });
    assertNoUndefinedOwnProperties(eEmptyLabels);

    const labelChartNode = chart(timelineBars({ categories: ["Q1"], values: [hugeF64] }), {
      width: 80,
      height: 40,
    });
    const eLabelWithChart = edge({
      from: port("card-a", "top"),
      to: port("chart-a", "top"),
      route: corridorRoute(16),
      stroke: { weight: 1, color: "ink", style: "dotted" },
      startArrow: "triangle",
      endArrow: "triangle",
      labels: [null, { node: labelChartNode, offset: { y: -4 } }, false],
    });
    expect(eLabelWithChart.labels).toEqual([{ node: labelChartNode, offset: { x: 0, y: -4 } }]);

    const diagViaArg = diagram(
      { label: "arch", connectors: [eSingleLabel, null, false, eLabelWithChart] },
      row({ gap: 20 }, [anchoredBox, anchoredChart]),
    );
    expect(diagViaArg.type).toBe("diagram");
    expect(diagViaArg.label).toBe("arch");
    expect(diagViaArg.connectors).toHaveLength(2);
    assertNoUndefinedOwnProperties(diagViaArg);

    const diagViaOption = diagram({
      child: row([anchoredBox, anchoredChart]),
      connectors: [eSingleLabel],
    });
    expect(diagViaOption.child.type).toBe("row");
    expect(Object.hasOwn(diagViaOption, "label")).toBe(false);

    // 3. assertFiniteDocumentSpec preserves chart f64 (> f32::MAX) inside BOTH diagram.child AND connector labels.
    const docWithDiagramCharts = document({
      defaultPageSize: { width: 600, height: 400 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      defaultTheme: "light",
      pages: [page({}, diagViaArg)],
    });
    expect(() => assertFiniteDocumentSpec(docWithDiagramCharts)).not.toThrow();
    const serialized = serializeDocumentSpec(docWithDiagramCharts);
    expect(serialized).toContain("1e+50");

    // Non-chart diagram numeric fields still reject f32 overflow / NaN.
    const badDiagramFloat = {
      ...docWithDiagramCharts,
      pages: [
        {
          type: "page",
          root: {
            type: "diagram",
            child: box(),
            connectors: [
              {
                type: "edge",
                from: { anchor: "a", side: "right", at: 1e50 },
                to: { anchor: "b", side: "left" },
                stroke: { weight: 1, color: "ink" },
              },
            ],
          },
        },
      ],
    };
    expectF10Error(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [badDiagramFloat]),
      "INVALID_VALUE",
    );

    // 4. Strict upfront F10Error("INVALID_VALUE") checks (never INVALID_BOX_STROKE on edge.stroke).
    expectInvalidValueAt(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink", extra: true },
      }),
      "stroke.extra",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink", style: "double" },
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: "ink",
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink" },
        extra: 1,
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: { anchor: "a", side: "right", extra: 1 },
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink" },
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        route: { type: "corridor", clearance: 10, extra: 1 },
        stroke: { weight: 1, color: "ink" },
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        route: { type: "elbow", bend: { type: "ratio", value: 0.5, extra: 1 } },
        stroke: { weight: 1, color: "ink" },
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink" },
        endArrow: "open",
      }),
      "INVALID_VALUE",
    );
    expectF10Error(
      invoke(edge, {
        from: port("a", "right"),
        to: port("b", "left"),
        stroke: { weight: 1, color: "ink" },
        labels: [{ at: 0.5 }],
      }),
      "INVALID_VALUE",
    );
    expectF10Error(invoke(port, 42, "right"), "INVALID_VALUE");
    expectF10Error(invoke(port, "a", "center"), "INVALID_VALUE");
    expectF10Error(invoke(port, "a", "right", Number.NaN), "INVALID_VALUE");
    expectF10Error(invoke(ratioBend, Number.POSITIVE_INFINITY), "INVALID_VALUE");
    expectF10Error(invoke(offsetBend, "10"), "INVALID_VALUE");
    expectF10Error(invoke(corridorRoute, Number.NaN), "INVALID_VALUE");
    expectF10Error(invoke(elbowRoute, { type: "bad", value: 1 }), "INVALID_VALUE");
    expectF10Error(invoke(connectorLabel, { extra: 1 }, box()), "INVALID_VALUE");
    expectF10Error(invoke(connectorLabel, { offset: { x: 1, z: 2 } }, box()), "INVALID_VALUE");
    expectF10Error(invoke(connectorLabel, {}, null), "INVALID_VALUE");
    // Connector label `segment` must be a non-negative u32 integer (`0..=0xffff_ffff`).
    expect(connectorLabel({ segment: -0 }, box())).toEqual({ node: box(), segment: 0 });
    expect(connectorLabel({ segment: 0xffff_ffff }, box())).toEqual({
      node: box(),
      segment: 0xffff_ffff,
    });
    for (const badSegment of [-1, 1.5, 0x1_0000_0000, Number.NaN, Number.POSITIVE_INFINITY, "0"]) {
      expectInvalidValueAt(invoke(connectorLabel, { segment: badSegment }, box()), "segment");
      expectInvalidValueAt(
        invoke(edge, {
          from: port("a", "right"),
          to: port("b", "left"),
          stroke: { weight: 1, color: "ink" },
          labels: [{ node: box(), segment: badSegment }],
        }),
        "labels[0].segment",
      );
    }

    // diagram child duplicate / missing / non-object & connectors validation.
    expectF10Error(invoke(diagram, { child: box(), connectors: [] }, box()), "INVALID_VALUE");
    expectF10Error(invoke(diagram, { connectors: [] }), "INVALID_VALUE");
    expectF10Error(invoke(diagram, { connectors: [] }, null), "INVALID_VALUE");
    expectF10Error(invoke(diagram, { child: box(), connectors: "bad" }), "INVALID_VALUE");
    expectF10Error(invoke(diagram, { child: box(), connectors: [42] }), "INVALID_VALUE");
    expectF10Error(invoke(diagram, { child: box(), connectors: [], extra: 1 }), "INVALID_VALUE");
  });

  it("Scenario 11: builds canonical bus & busBranch specs, walks branch-label chart f64, validates strictly, and matches node/root export parity", async () => {
    const hugeF64 = 1e50;
    const branchChartNode = chart(timelineBars({ categories: ["Q1"], values: [hugeF64] }), {
      width: 80,
      height: 40,
    });
    const trunkChartNode = chart(timelineBars({ categories: ["Q2"], values: [hugeF64] }), {
      width: 80,
      height: 40,
    });

    // 1. busBranch with omitted / nullish / single / array labels.
    const brBare = busBranch(port("b1", "top"));
    expect(brBare).toEqual({ to: { anchor: "b1", side: "top" } });
    expect(Object.hasOwn(brBare, "labels")).toBe(false);
    assertNoUndefinedOwnProperties(brBare);

    const brNullish = busBranch(port("b1", "top"), [null, false, undefined]);
    expect(brNullish).toEqual({ to: { anchor: "b1", side: "top" } });
    expect(Object.hasOwn(brNullish, "labels")).toBe(false);

    const brSingle = busBranch(port("b1", "top", 0.25), text("body", "left"));
    expect(brSingle).toEqual({
      to: { anchor: "b1", side: "top", at: 0.25 },
      labels: [{ node: text("body", "left") }],
    });
    assertNoUndefinedOwnProperties(brSingle);

    const brMulti = busBranch(port("b2", "top"), [
      null,
      connectorLabel({ at: 0, offset: { y: -4 } }, branchChartNode),
      false,
    ]);
    expect(brMulti).toEqual({
      to: { anchor: "b2", side: "top" },
      labels: [{ node: branchChartNode, at: 0, offset: { x: 0, y: -4 } }],
    });
    assertNoUndefinedOwnProperties(brMulti);

    // 2. bus with bare PortSpec shorthand, object branches, busBranch(), nullish compaction, bends, arrows, and labels.
    const minimalBus = bus({
      from: port("hub", "bottom"),
      branches: [port("b1", "top"), null, false, undefined, { to: port("b2", "top") }],
      stroke: { weight: 1.5, color: "ink" },
      labels: [null, false, undefined],
    });
    expect(minimalBus).toEqual({
      type: "bus",
      from: { anchor: "hub", side: "bottom" },
      branches: [{ to: { anchor: "b1", side: "top" } }, { to: { anchor: "b2", side: "top" } }],
      stroke: { weight: 1.5, color: "ink" },
    });
    expect(Object.keys(minimalBus)).toEqual(["type", "from", "branches", "stroke"]);
    expect(Object.hasOwn(minimalBus, "bend")).toBe(false);
    expect(Object.hasOwn(minimalBus, "startArrow")).toBe(false);
    expect(Object.hasOwn(minimalBus, "endArrow")).toBe(false);
    expect(Object.hasOwn(minimalBus, "labels")).toBe(false);
    assertNoUndefinedOwnProperties(minimalBus);

    const fullBus = bus({
      from: port("hub", "bottom", 0.5),
      branches: [
        port("b1", "top"),
        { to: port("b2", "top"), labels: text("body", "mid") },
        brMulti,
      ],
      bend: ratioBend(0.4),
      stroke: { weight: 1.25, color: "ink", style: "dashed" },
      startArrow: "triangle",
      endArrow: "triangle",
      labels: trunkChartNode,
    });
    expect(Object.keys(fullBus)).toEqual([
      "type",
      "from",
      "branches",
      "bend",
      "stroke",
      "startArrow",
      "endArrow",
      "labels",
    ]);
    expect(fullBus.bend).toEqual({ type: "ratio", value: 0.4 });
    expect(fullBus.branches).toHaveLength(3);
    expect(fullBus.branches[1]?.labels).toEqual([{ node: text("body", "mid") }]);
    expect(fullBus.labels).toEqual([{ node: trunkChartNode }]);
    assertNoUndefinedOwnProperties(fullBus);

    const offsetBus = bus({
      from: port("hub", "right"),
      branches: [port("b1", "left")],
      bend: offsetBend(14),
      stroke: { weight: 1, color: "ink", style: "dotted" },
    });
    expect(offsetBus.bend).toEqual({ type: "offset", value: 14 });

    // 3. assertFiniteDocumentSpec preserves f64 chart values inside BOTH trunk labels AND branch labels.
    const docWithBusCharts = document({
      defaultPageSize: { width: 600, height: 400 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      defaultTheme: "light",
      pages: [page({}, diagram({ connectors: [fullBus] }, box()))],
    });
    expect(() => assertFiniteDocumentSpec(docWithBusCharts)).not.toThrow();
    const serialized = serializeDocumentSpec(docWithBusCharts);
    expect(serialized).toContain("1e+50");

    // Non-chart bus numeric fields still reject f32 overflow (`branches[0].to.at`).
    const badBusFloat = {
      ...docWithBusCharts,
      pages: [
        {
          type: "page",
          root: {
            type: "diagram",
            child: box(),
            connectors: [
              {
                type: "bus",
                from: { anchor: "hub", side: "bottom" },
                branches: [{ to: { anchor: "b1", side: "top", at: 1e50 } }],
                stroke: { weight: 1, color: "ink" },
              },
            ],
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [badBusFloat]),
      "pages[0].root.connectors[0].branches[0].to.at",
    );

    // 4. Strict upfront F10Error("INVALID_VALUE") + exact astPath checks on bus / busBranch.
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [port("b1", "top")],
        stroke: { weight: 1, color: "ink" },
        extra: 1,
      }),
      "extra",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: "not-an-array",
        stroke: { weight: 1, color: "ink" },
      }),
      "branches",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        stroke: { weight: 1, color: "ink" },
      }),
      "branches",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [{ to: port("b1", "top"), extra: true }],
        stroke: { weight: 1, color: "ink" },
      }),
      "branches[0].extra",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [{ to: { anchor: "b1", side: "top", at: Number.NaN } }],
        stroke: { weight: 1, color: "ink" },
      }),
      "branches[0].to.at",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [{ to: port("b1", "top"), labels: [{ node: box(), segment: -1 }] }],
        stroke: { weight: 1, color: "ink" },
      }),
      "branches[0].labels[0].segment",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [port("b1", "top")],
        bend: { type: "ratio", value: Number.POSITIVE_INFINITY },
        stroke: { weight: 1, color: "ink" },
      }),
      "bend.value",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [port("b1", "top")],
        stroke: { weight: 1, color: "ink", extra: 1 },
      }),
      "stroke.extra",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [port("b1", "top")],
        stroke: { weight: 1, color: "ink" },
        startArrow: "open",
      }),
      "startArrow",
    );
    expectInvalidValueAt(
      invoke(bus, {
        from: port("hub", "bottom"),
        branches: [port("b1", "top")],
        stroke: { weight: 1, color: "ink" },
        endArrow: "diamond",
      }),
      "endArrow",
    );
    expectInvalidValueAt(invoke(busBranch, { anchor: "b1", side: "top", extra: 1 }), "to.extra");
    expectInvalidValueAt(
      invoke(busBranch, port("b1", "top"), [{ node: box(), segment: 1.5 }]),
      "labels[0].segment",
    );

    // 5. Export parity between ts/src/index.ts and ts/src/node/root.ts.
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.bus).toBe(bus);
    expect(nodeRoot.busBranch).toBe(busBranch);
  });

  it("Scenario 9 (builders): supports optional id across all node builders, spacer, and image wrap/unwrap with strict string validation", () => {
    const namedBox = box({ id: "b1", padding: 4 });
    expect(namedBox).toEqual({ type: "box", id: "b1", padding: edges(4) });
    assertNoUndefinedOwnProperties(namedBox);

    const namedSpacer = spacer({ height: 12, id: "sp1" });
    expect(namedSpacer).toEqual({ type: "box", id: "sp1", height: 12 });
    expectTypeOf(namedSpacer).toEqualTypeOf<BoxSpec>();

    const namedStack = stack({ id: "st1", gap: 4 }, []);
    expect(namedStack).toEqual({ type: "stack", id: "st1", gap: 4, children: [] });

    const namedRow = row({ id: "r1" }, []);
    expect(namedRow).toEqual({ type: "row", id: "r1", children: [] });

    const namedGrid = grid({ id: "g1", cols: 2 }, []);
    expect(namedGrid.id).toBe("g1");

    const namedLayer = layer({ id: "ly1" }, []);
    expect(namedLayer).toEqual({ type: "layer", id: "ly1", children: [] });

    const namedText = text("body", "hello", { id: "t1" });
    expect(namedText).toEqual({
      type: "text",
      id: "t1",
      textStyle: "body",
      runs: [{ type: "text", text: "hello" }],
    });

    const namedList = list({
      id: "ls1",
      textStyle: "body",
      marker: discMarker(3),
      indent: 12,
      subIndent: 10,
      items: ["one"],
    });
    expect(namedList.id).toBe("ls1");

    const namedTable = table({
      id: "tb1",
      tableStyle: "clean",
      columns: [tableColumn(fr(1))],
      rows: [["val"]],
    });
    expect(namedTable.id).toBe("tb1");

    const namedRule = rule("horizontal", { id: "rl1", weight: 1, color: "ink" });
    expect(namedRule.id).toBe("rl1");

    const namedDiagram = diagram({ id: "dg1", connectors: [] }, box());
    expect(namedDiagram.id).toBe("dg1");

    // image(key, { id }) stays an ImageSpec (hasBoxWrapperOption ignores id);
    // adding a box wrapper option moves id onto the outer BoxSpec and omits it from inner ImageSpec.
    const unwrappedImage = image("hero", { id: "img-leaf", fit: "contain" });
    expectTypeOf(unwrappedImage).toEqualTypeOf<ImageSpec>();
    expect(unwrappedImage).toEqual({
      type: "image",
      id: "img-leaf",
      key: "hero",
      fit: "contain",
    });

    const wrappedImage = image("hero", { id: "img-wrap", width: 80, fit: "cover" });
    expect(wrappedImage).toEqual({
      type: "box",
      id: "img-wrap",
      width: 80,
      child: { type: "image", key: "hero", fit: "cover" },
    });
    if (wrappedImage.type === "box" && wrappedImage.child !== undefined) {
      expect(Object.hasOwn(wrappedImage.child, "id")).toBe(false);
    }

    // Omitting id does not emit an `id` own property.
    expect(Object.hasOwn(box(), "id")).toBe(false);
    expect(Object.hasOwn(text("body", "plain"), "id")).toBe(false);
    expect(Object.hasOwn(image("hero"), "id")).toBe(false);

    // Non-string id throws F10Error("INVALID_VALUE", { astPath: "id" }) across all builders.
    const badIds: readonly unknown[] = [123, null, true, {}, []];
    for (const badId of badIds) {
      expectInvalidValueAt(invoke(page, { id: badId }), "id");
      expectInvalidValueAt(invoke(box, { id: badId }), "id");
      expectInvalidValueAt(invoke(spacer, { height: 8, id: badId }), "id");
      expectInvalidValueAt(invoke(stack, { id: badId }, []), "id");
      expectInvalidValueAt(invoke(row, { id: badId }, []), "id");
      expectInvalidValueAt(invoke(grid, { id: badId, cols: 2 }, []), "id");
      expectInvalidValueAt(invoke(layer, { id: badId }, []), "id");
      expectInvalidValueAt(invoke(text, "body", "x", { id: badId }), "id");
      expectInvalidValueAt(
        invoke(list, {
          id: badId,
          textStyle: "body",
          marker: discMarker(3),
          indent: 10,
          subIndent: 8,
        }),
        "id",
      );
      expectInvalidValueAt(
        invoke(table, { id: badId, tableStyle: "clean", columns: [tableColumn(fr(1))] }),
        "id",
      );
      expectInvalidValueAt(invoke(image, "hero", { id: badId }), "id");
      expectInvalidValueAt(invoke(image, "hero", { id: badId, width: 60 }), "id");
      expectInvalidValueAt(
        invoke(rule, "horizontal", { id: badId, weight: 1, color: "ink" }),
        "id",
      );
      expectInvalidValueAt(invoke(diagram, { id: badId, connectors: [] }, box()), "id");
    }

    // Unknown property alongside valid id still throws INVALID_VALUE.
    expectInvalidValueAt(invoke(box, { id: "ok", bogus: 1 }), "bogus");
    expectInvalidValueAt(invoke(spacer, { height: 8, id: "ok", bogus: 1 }), "bogus");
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
