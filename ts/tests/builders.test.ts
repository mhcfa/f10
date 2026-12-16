import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, expectTypeOf, it } from "vitest";

import {
  autoSlot,
  autoTrack,
  box,
  dashedBorder,
  dashMarker,
  discMarker,
  document,
  dottedBorder,
  doubleBorder,
  edges,
  emph,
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
  page,
  PAGE_SIZES,
  pageNumber,
  pageRef,
  pageSize,
  pt,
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
  totalPages,
  vRule,
  vSpacer,
} from "../src/index.js";
import type {
  BoxSpec,
  BoxStrokeInput,
  ImageLeafOptions,
  ImageOptions,
  ImageSpec,
} from "../src/index.js";
import { assertNoUndefinedOwnProperties, expectF10Error } from "./helpers/assertions.js";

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

  it("rejects unknown own keys in spacer() upfront (including wider BoxOptions objects and undefined values)", () => {
    const widerOpts = {
      width: 10,
      height: 20,
      label: "gap",
      padding: 8,
      fill: "surface",
      child: box(),
    };
    const widerErr = expectF10Error(
      () => Reflect.apply(spacer, undefined, [widerOpts]),
      "INVALID_VALUE",
    );
    expect(widerErr.astPath).toBe("padding");

    const undefTypoErr = expectF10Error(
      () => Reflect.apply(spacer, undefined, [{ width: 10, typo: undefined }]),
      "INVALID_VALUE",
    );
    expect(undefTypoErr.astPath).toBe("typo");
  });

  it("rejects non-plain/primitive/null inputs, non-array collections, and unknown own keys across all core builders and shorthands", () => {
    const validTheme = theme({
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
    });
    const validDocInput = {
      defaultPageSize: pageSize("16:9"),
      themes: { light: validTheme },
      defaultTheme: "light",
      pages: [page()],
    };
    const validListOpts = {
      textStyle: "body",
      marker: discMarker(4),
      indent: 12,
      subIndent: 12,
    };
    const validTableOpts = {
      tableStyle: "basic",
      columns: [tableColumn(fr(1))],
    };
    const customProto: unknown = Object.create({ width: 100 });
    const badObjects: readonly unknown[] = [null, 42, "bad", true, [], new Date(), customProto];

    // Optional-options builders reject null/primitive/non-plain options instead of silently dropping them.
    for (const bad of badObjects) {
      expectF10Error(() => Reflect.apply(page, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(box, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(numberMarker, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(text, undefined, ["body", "hi", bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(tableColumn, undefined, [fr(1), bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(tableCell, undefined, ["hi", bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(tableHeaderRow, undefined, [["a"], bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(tableRow, undefined, [["a"], bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(image, undefined, ["hero", bad]), "INVALID_VALUE");
    }

    // Required-options builders reject null/undefined/primitive/non-plain inputs.
    for (const bad of [...badObjects, undefined]) {
      expectF10Error(() => Reflect.apply(document, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(spacer, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(gridItem, undefined, [bad, box()]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(grid, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(layerItem, undefined, [bad, box()]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(list, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(table, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(rule, undefined, ["horizontal", bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(hRule, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(vRule, undefined, [bad]), "INVALID_VALUE");
    }
    for (const bad of [null, undefined, 42, "bad", true, new Date(), customProto]) {
      expectF10Error(() => Reflect.apply(stack, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(row, undefined, [bad]), "INVALID_VALUE");
      expectF10Error(() => Reflect.apply(layer, undefined, [bad]), "INVALID_VALUE");
    }

    // Non-array collections & primitive child items throw INVALID_VALUE (never raw TypeError or string-splitting).
    expect(
      expectF10Error(
        () => Reflect.apply(document, undefined, [{ ...validDocInput, pages: "not-array" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("pages");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(document, undefined, [
            { ...validDocInput, metadata: { keywords: "finance" } },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("metadata.keywords");
    expect(
      expectF10Error(
        () => Reflect.apply(document, undefined, [{ ...validDocInput, metadata: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("metadata");
    expect(
      expectF10Error(
        () => Reflect.apply(document, undefined, [{ ...validDocInput, defaultPageSize: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("defaultPageSize");
    expect(
      expectF10Error(
        () => Reflect.apply(document, undefined, [{ ...validDocInput, themes: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("themes");
    expect(
      expectF10Error(() => Reflect.apply(page, undefined, [{ size: null }]), "INVALID_VALUE")
        .astPath,
    ).toBe("size");
    expect(
      expectF10Error(() => Reflect.apply(stack, undefined, [{}, "bad"]), "INVALID_VALUE").astPath,
    ).toBe("children");
    expect(
      expectF10Error(() => Reflect.apply(stack, undefined, [["not-a-node"]]), "INVALID_VALUE")
        .astPath,
    ).toBe("children[0]");
    expectF10Error(() => Reflect.apply(stack, undefined, [[box()], [box()]]), "INVALID_VALUE");
    expect(
      expectF10Error(() => Reflect.apply(row, undefined, [{}, "bad"]), "INVALID_VALUE").astPath,
    ).toBe("children");
    expect(
      expectF10Error(() => Reflect.apply(row, undefined, [[123]]), "INVALID_VALUE").astPath,
    ).toBe("children[0]");
    expectF10Error(() => Reflect.apply(row, undefined, [[box()], [box()]]), "INVALID_VALUE");
    expect(
      expectF10Error(() => Reflect.apply(layer, undefined, [{}, "bad"]), "INVALID_VALUE").astPath,
    ).toBe("children");
    expect(
      expectF10Error(() => Reflect.apply(layer, undefined, [["bad"]]), "INVALID_VALUE").astPath,
    ).toBe("children[0]");
    expectF10Error(() => Reflect.apply(layer, undefined, [[box()], [box()]]), "INVALID_VALUE");
    expect(
      expectF10Error(() => Reflect.apply(grid, undefined, [{ columns: "bad" }]), "INVALID_VALUE")
        .astPath,
    ).toBe("columns");
    expect(
      expectF10Error(() => Reflect.apply(grid, undefined, [{ columns: null }]), "INVALID_VALUE")
        .astPath,
    ).toBe("columns");
    expect(
      expectF10Error(
        () => Reflect.apply(grid, undefined, [{ cols: 2, rows: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("rows");
    expect(
      expectF10Error(
        () => Reflect.apply(grid, undefined, [{ cols: 2, rows: null }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("rows");
    expect(
      expectF10Error(() => Reflect.apply(grid, undefined, [{ cols: 2 }, "bad"]), "INVALID_VALUE")
        .astPath,
    ).toBe("children");
    expect(
      expectF10Error(() => Reflect.apply(grid, undefined, [{ cols: 2 }, [123]]), "INVALID_VALUE")
        .astPath,
    ).toBe("children[0]");
    expect(
      expectF10Error(() => Reflect.apply(listItem, undefined, ["a", "bad"]), "INVALID_VALUE")
        .astPath,
    ).toBe("children");
    expect(
      expectF10Error(
        () => Reflect.apply(list, undefined, [{ ...validListOpts, items: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("items");
    expect(
      expectF10Error(() => Reflect.apply(list, undefined, [validListOpts, "bad"]), "INVALID_VALUE")
        .astPath,
    ).toBe("items");
    expect(
      expectF10Error(() => Reflect.apply(list, undefined, [validListOpts, [123]]), "INVALID_VALUE")
        .astPath,
    ).toBe("items[0]");
    expect(
      expectF10Error(
        () => Reflect.apply(list, undefined, [validListOpts, [{ runs: "a", children: "bad" }]]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("items[0].children");
    expect(
      expectF10Error(
        () => Reflect.apply(table, undefined, [{ ...validTableOpts, columns: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("columns");
    expect(
      expectF10Error(
        () => Reflect.apply(table, undefined, [{ ...validTableOpts, headers: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("headers");
    expect(
      expectF10Error(
        () => Reflect.apply(table, undefined, [{ ...validTableOpts, rows: "bad" }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("rows");
    expect(
      expectF10Error(
        () => Reflect.apply(table, undefined, [{ ...validTableOpts, rows: [[123]] }]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("rows[0].cells[0]");
    expect(
      expectF10Error(
        () =>
          Reflect.apply(table, undefined, [
            { ...validTableOpts, headers: [{ cells: "not-array" }] },
          ]),
        "INVALID_VALUE",
      ).astPath,
    ).toBe("headers[0].cells");
    expect(
      expectF10Error(() => Reflect.apply(tableHeaderRow, undefined, ["not-array"]), "INVALID_VALUE")
        .astPath,
    ).toBe("cells");
    expect(
      expectF10Error(() => Reflect.apply(tableRow, undefined, ["not-array"]), "INVALID_VALUE")
        .astPath,
    ).toBe("cells");

    // Unknown own keys (both defined and undefined values) fail upfront across every builder and shorthand.
    for (const extraVal of [1, undefined]) {
      const unknownCases: readonly (readonly [
        (...args: never[]) => unknown,
        readonly unknown[],
        string,
      ])[] = [
        [edges, [{ top: 4, typo: extraVal }], "edges.typo"],
        [
          linearGradient,
          [
            {
              start: { x: 0, y: 0 },
              end: { x: 1, y: 1 },
              stops: [{ offset: 0, color: "ink" }],
              type: "linearGradient",
            },
          ],
          "type",
        ],
        [numberMarker, [{ start: 1, typo: extraVal }], "typo"],
        [document, [{ ...validDocInput, typo: extraVal }], "typo"],
        [
          document,
          [{ ...validDocInput, defaultPageSize: { width: 100, height: 100, typo: extraVal } }],
          "defaultPageSize.typo",
        ],
        [
          document,
          [{ ...validDocInput, metadata: { title: "T", typo: extraVal } }],
          "metadata.typo",
        ],
        [
          document,
          [{ ...validDocInput, themes: { light: { ...validTheme, typo: extraVal } } }],
          'themes["light"].typo',
        ],
        [page, [{ id: "p1", typo: extraVal }], "typo"],
        [page, [{ size: { width: 100, height: 100, typo: extraVal } }], "size.typo"],
        [box, [{ width: 100, typo: extraVal }], "typo"],
        [box, [{ padding: { top: 4, typo: extraVal } }], "padding.typo"],
        [stack, [{ gap: 4, typo: extraVal }], "typo"],
        [stack, [[{ node: box(), typo: extraVal }]], "children[0].typo"],
        [row, [{ gap: 4, typo: extraVal }], "typo"],
        [row, [[{ node: box(), typo: extraVal }]], "children[0].typo"],
        [layer, [{ label: "l", typo: extraVal }], "typo"],
        [layer, [[{ node: box(), typo: extraVal }]], "children[0].typo"],
        [layerItem, [{ align: "start", typo: extraVal }, box()], "typo"],
        [gridItem, [{ col: 0, typo: extraVal }, box()], "typo"],
        [grid, [{ cols: 2, typo: extraVal }], "typo"],
        [grid, [{ cols: 2 }, [{ node: box(), typo: extraVal }]], "children[0].typo"],
        [text, ["body", "hi", { typo: extraVal }], "typo"],
        [list, [{ ...validListOpts, typo: extraVal }], "typo"],
        [list, [validListOpts, [{ runs: "a", typo: extraVal }]], "items[0].typo"],
        [tableColumn, [fr(1), { width: fr(2), typo: extraVal }], "width"],
        [
          table,
          [{ ...validTableOpts, columns: [{ width: fr(1), typo: extraVal }] }],
          "columns[0].typo",
        ],
        [tableCell, ["a", { runs: "b", typo: extraVal }], "runs"],
        [
          table,
          [{ ...validTableOpts, rows: [[{ runs: "a", typo: extraVal }]] }],
          "rows[0].cells[0].typo",
        ],
        [tableHeaderRow, [["a"], { typo: extraVal }], "typo"],
        [
          table,
          [{ ...validTableOpts, headers: [{ cells: ["a"], typo: extraVal }] }],
          "headers[0].typo",
        ],
        [tableRow, [["a"], { typo: extraVal }], "typo"],
        [table, [{ ...validTableOpts, rows: [{ cells: ["a"], typo: extraVal }] }], "rows[0].typo"],
        [table, [{ ...validTableOpts, typo: extraVal }], "typo"],
        [image, ["hero", { child: box(), typo: extraVal }], "child"],
        [rule, ["horizontal", { weight: 1, color: "ink", typo: extraVal }], "typo"],
        [hRule, [{ weight: 1, color: "ink", typo: extraVal }], "typo"],
        [vRule, [{ weight: 1, color: "ink", typo: extraVal }], "typo"],
      ];
      for (const [fn, args, expectedPath] of unknownCases) {
        const err = expectF10Error(() => {
          Reflect.apply(fn, undefined, args);
        }, "INVALID_VALUE");
        expect(err.astPath).toBe(expectedPath);
      }
    }

    // Prototype-chain key isolation: null-prototype objects work cleanly; inherited Object.prototype keys are ignored.
    const nullProtoBox: unknown = Object.assign(Object.create(null), { width: 40 });
    expect(Reflect.apply(box, undefined, [nullProtoBox])).toEqual({ type: "box", width: 40 });

    const objProto: unknown = Object.getPrototypeOf({});
    if (typeof objProto === "object" && objProto !== null) {
      Reflect.defineProperty(objProto, "node", {
        value: box(),
        enumerable: false,
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "type", {
        value: "text",
        enumerable: false,
        configurable: true,
        writable: true,
      });
      try {
        // Inherited `node` on Object.prototype must not misclassify a plain NodeSpec as a FlexItemSpec.
        expect(stack([box({ width: 10 })])).toEqual({
          type: "stack",
          children: [{ size: { type: "auto" }, node: { type: "box", width: 10 } }],
        });
        // Inherited `type` on Object.prototype must not misclassify a ListItemObjectInput or TableCellObjectInput as InlineSpec.
        expect(list(validListOpts, [{ runs: "Bullet" }])).toMatchObject({
          items: [{ runs: [{ type: "text", text: "Bullet" }] }],
        });
        expect(table({ ...validTableOpts, rows: [[{ runs: "Cell" }]] })).toMatchObject({
          rows: [{ cells: [{ runs: [{ type: "text", text: "Cell" }] }] }],
        });
      } finally {
        Reflect.deleteProperty(objProto, "node");
        Reflect.deleteProperty(objProto, "type");
      }
    }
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
