import { describe, expect, it } from "vitest";

import { chart, flex, isF10Error, timelineBars } from "f10";
import type { BoxSpec, ErrorCode, GridSpec, NodeSpec, StackSpec } from "f10";
import { compile } from "f10/node";

import { consultingDocument, consultingPage, module, p, slideGrid } from "../src/index.js";

function expectF10Error(fn: () => unknown, code: ErrorCode, astPath?: string): void {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(isF10Error(caught)).toBe(true);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(${code}), got ${String(caught)}`);
  }
  expect(caught.code).toBe(code);
  if (astPath !== undefined) {
    expect(caught.astPath).toBe(astPath);
  }
}

function unwrapGrid(node: NodeSpec): GridSpec {
  if (node.type === "box" && node.child?.type === "grid") {
    return node.child;
  }
  if (node.type === "stack") {
    const last = node.children[node.children.length - 1]?.node;
    if (last?.type === "grid") {
      return last;
    }
  }
  throw new Error(`expected GridSpec inside slideGrid output, got ${node.type}`);
}

function expectBox(node: NodeSpec | undefined): BoxSpec {
  expect(node?.type).toBe("box");
  if (node?.type !== "box") {
    throw new Error(`expected BoxSpec, got ${String(node?.type)}`);
  }
  return node;
}

function expectStack(node: NodeSpec | undefined): StackSpec {
  expect(node?.type).toBe("stack");
  if (node?.type !== "stack") {
    throw new Error(`expected StackSpec, got ${String(node?.type)}`);
  }
  return node;
}

function buildSparseGrid(dividers: "both" | "vertical" | "horizontal" | "none"): GridSpec {
  return unwrapGrid(
    slideGrid({ dividers, hairline: { weight: 0.75, color: "borderStrong", style: "dashed" } }, [
      module({ span: "6x3", col: 0, row: 0 }, p("TL")),
      module({ span: "6x3", col: 6, row: 0 }, p("TR")),
      module({ span: "6x3", col: 0, row: 3 }, p("BL")),
      // Bottom-right (6,3,6,3) intentionally empty.
    ]),
  );
}

describe("slideGrid auto-flow packing and single-side-owned hairlines (Scenario 4)", () => {
  it("packs 4x5 x 3 + 12x1 in row flow with exact 0-based rects, single-side strokes, and insets", () => {
    const node = slideGrid([
      module({ span: "4x5" }, p("A")),
      module({ span: "4x5" }, p("B")),
      module({ span: "4x5" }, p("C")),
      module({ span: "12x1" }, p("Footer band")),
    ]);
    const g = unwrapGrid(node);
    expect(g.colGap).toBe(0);
    expect(g.rowGap).toBe(0);
    expect(g.columns).toHaveLength(12);
    expect(g.rows).toHaveLength(6);

    const rects = g.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan]);
    expect(rects).toStrictEqual([
      [0, 0, 4, 5],
      [4, 0, 4, 5],
      [8, 0, 4, 5],
      [0, 5, 12, 1],
    ]);

    const side = { weight: 0.5, color: "borderLight" };
    const [a, b, c, d] = g.children.map((item) => expectBox(item.node));

    // Only right/bottom strokes, never top/left, never outer grid boundary.
    expect(a?.stroke).toStrictEqual({ right: side, bottom: side });
    expect(b?.stroke).toStrictEqual({ right: side, bottom: side });
    expect(c?.stroke).toStrictEqual({ bottom: side });
    expect(d?.stroke).toBeUndefined();

    // Divided insets 16.5pt horizontal / 15pt vertical; outer edges flush (0/3/4.5 floor).
    expect(a?.padding).toStrictEqual({ top: 3, right: 16.5, bottom: 15, left: 0 });
    expect(b?.padding).toStrictEqual({ top: 3, right: 16.5, bottom: 15, left: 16.5 });
    expect(c?.padding).toStrictEqual({ top: 3, right: 0, bottom: 15, left: 16.5 });
    expect(d?.padding).toStrictEqual({ top: 15, right: 0, bottom: 4.5, left: 0 });
  });

  it("tiles asymmetric 7x4 + 5x6 + 7x2 and column-flow 6x3 x 4 layouts", () => {
    const asym = unwrapGrid(
      slideGrid([
        module({ span: "7x4" }, p("Main")),
        module({ span: "5x6" }, p("Sidebar")),
        module({ span: { colSpan: 7, rowSpan: 2 } }, p("Bottom")),
      ]),
    );
    expect(asym.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [0, 0, 7, 4],
      [7, 0, 5, 6],
      [0, 4, 7, 2],
    ]);
    const side = { weight: 0.5, color: "borderLight" };
    expect(expectBox(asym.children[0]?.node).stroke).toStrictEqual({ right: side, bottom: side });
    expect(expectBox(asym.children[1]?.node).stroke).toBeUndefined();
    expect(expectBox(asym.children[2]?.node).stroke).toStrictEqual({ right: side });

    const colFlow = unwrapGrid(
      slideGrid({ flow: "col" }, [
        module({ span: "6x3" }, p("1")),
        module({ span: "6x3" }, p("2")),
        module({ span: "6x3" }, p("3")),
        module({ span: "6x3" }, p("4")),
      ]),
    );
    expect(colFlow.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [0, 0, 6, 3],
      [0, 3, 6, 3],
      [6, 0, 6, 3],
      [6, 3, 6, 3],
    ]);
  });

  it("packs in 3 passes: fully pinned -> partially pinned -> unpinned", () => {
    const g = unwrapGrid(
      slideGrid([
        module({ span: "6x6" }, p("Auto flows right")),
        module({ span: "6x6", col: 0, row: 0 }, p("Pinned left")),
      ]),
    );
    expect(g.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [6, 0, 6, 6],
      [0, 0, 6, 6],
    ]);

    const rowPartial = unwrapGrid(
      slideGrid([
        module({ span: "12x3" }, p("Unpinned flows below")),
        module({ span: "12x3", row: 0 }, p("Row-pinned top")),
      ]),
    );
    expect(rowPartial.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [0, 3, 12, 3],
      [0, 0, 12, 3],
    ]);

    const colPartial = unwrapGrid(
      slideGrid([
        module({ span: "6x6" }, p("Unpinned flows right")),
        module({ span: "6x6", col: 0 }, p("Col-pinned left")),
      ]),
    );
    expect(colPartial.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [6, 0, 6, 6],
      [0, 0, 6, 6],
    ]);

    const allThreeTiers = unwrapGrid(
      slideGrid([
        module({ span: "4x3" }, p("Unpinned")),
        module({ span: "4x3", row: 0 }, p("Partial row 0")),
        module({ span: "4x3", col: 0, row: 0 }, p("Fully pinned (0,0)")),
      ]),
    );
    expect(allThreeTiers.children.map((c) => [c.col, c.row, c.colSpan, c.rowSpan])).toStrictEqual([
      [8, 0, 4, 3],
      [4, 0, 4, 3],
      [0, 0, 4, 3],
    ]);
  });

  it("omits strokes on edges touching empty cells and respects all divider modes and custom hairline", () => {
    const h = { weight: 0.75, color: "borderStrong", style: "dashed" };
    const both = buildSparseGrid("both");
    expect(expectBox(both.children[0]?.node).stroke).toStrictEqual({ right: h, bottom: h });
    // TR borders empty quadrant below -> NO bottom stroke and edgeBottom=0 (not bottom row).
    expect(expectBox(both.children[1]?.node).stroke).toBeUndefined();
    expect(expectBox(both.children[1]?.node).padding).toStrictEqual({
      top: 3,
      right: 0,
      bottom: 0,
      left: 16.5,
    });
    // BL borders empty quadrant on right -> NO right stroke and floorInset=4.5 (bottom row).
    expect(expectBox(both.children[2]?.node).stroke).toBeUndefined();
    expect(expectBox(both.children[2]?.node).padding).toStrictEqual({
      top: 15,
      right: 0,
      bottom: 4.5,
      left: 0,
    });

    expect(expectBox(buildSparseGrid("vertical").children[0]?.node).stroke).toStrictEqual({
      right: h,
    });
    expect(expectBox(buildSparseGrid("horizontal").children[0]?.node).stroke).toStrictEqual({
      bottom: h,
    });
    expect(expectBox(buildSparseGrid("none").children[0]?.node).stroke).toBeUndefined();
    // Insets still separate neighbors even when dividers are hidden.
    expect(expectBox(buildSparseGrid("none").children[0]?.node).padding).toStrictEqual({
      top: 3,
      right: 16.5,
      bottom: 15,
      left: 0,
    });
  });

  it("propagates slideGrid format to modules omitting format and defaults omitted span to full grid", () => {
    const g = unwrapGrid(
      slideGrid({ format: "4:5", cols: 4, rows: 2 }, [
        module({ title: "Heading" }, [p("One"), p("Two")]),
      ]),
    );
    expect(g.children[0]?.colSpan).toBe(4);
    expect(g.children[0]?.rowSpan).toBe(2);
    const contentStack = expectStack(expectBox(g.children[0]?.node).child);
    // 4:5 moduleTitleToBody = 6.5 (vs 12.5 on 16:9), moduleBody = 9.5 (vs 7.5 on 16:9).
    expect(expectBox(contentStack.children[1]?.node).height).toBe(6.5);
    expect(expectBox(contentStack.children[3]?.node).height).toBe(9.5);
  });
});

describe("scoped theme / fill hairline isolation (Scenario 5)", () => {
  it("isolates hairline stroke on an outer theme-less box and applies tintedCardPadding inside", () => {
    const gridBody = slideGrid({ title: "Scoped card demo" }, [
      module({ span: "4x6", theme: "dark", fill: "canvas", label: "dark-mod" }, p("Dark insight")),
      module({ span: "4x6", fill: "surface", padding: 18 }, p("Custom pad")),
      module({ span: "4x6" }, p("Plain neighbor")),
    ]);
    const g = unwrapGrid(gridBody);

    // Module 0: dark scoped theme + fill -> outer box owns hairline without theme/fill.
    const darkOuter = expectBox(g.children[0]?.node);
    expect(darkOuter.label).toBe("dark-mod");
    expect(darkOuter.theme).toBeUndefined();
    expect(darkOuter.fill).toBeUndefined();
    expect(darkOuter.stroke).toStrictEqual({ right: { weight: 0.5, color: "borderLight" } });
    const darkInner = expectBox(darkOuter.child);
    expect(darkInner.theme).toBe("dark");
    expect(darkInner.fill).toStrictEqual({ type: "solid", color: "canvas" });
    expect(darkInner.padding).toStrictEqual({ top: 12, right: 12, bottom: 12, left: 12 });

    // Module 1: tinted fill with custom padding override.
    const tintedOuter = expectBox(g.children[1]?.node);
    expect(tintedOuter.stroke).toStrictEqual({ right: { weight: 0.5, color: "borderLight" } });
    const tintedInner = expectBox(tintedOuter.child);
    expect(tintedInner.fill).toStrictEqual({ type: "solid", color: "surface" });
    expect(tintedInner.padding).toStrictEqual({ top: 18, right: 18, bottom: 18, left: 18 });

    // Module 2: plain module emits a single box directly wrapping content stack.
    const plainBox = expectBox(g.children[2]?.node);
    expect(plainBox.child?.type).toBe("stack");
    expect(plainBox.stroke).toBeUndefined();

    const compiled = compile(consultingDocument({ pages: [consultingPage({}, gridBody)] }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
      expect(compiled.emitPdf().byteLength).toBeGreaterThan(100);
    } finally {
      compiled.dispose();
    }
  });

  it("emits a single box for tinted or themed modules when no hairline stroke is owned", () => {
    const rightmost = unwrapGrid(
      slideGrid([
        module({ span: "6x6" }, p("Left plain")),
        module(
          { span: "6x6", theme: "dark", fill: "canvas", label: "dark-right" },
          p("Right dark"),
        ),
      ]),
    );
    const darkRight = expectBox(rightmost.children[1]?.node);
    expect(darkRight.label).toBe("dark-right");
    expect(darkRight.theme).toBe("dark");
    expect(darkRight.fill).toStrictEqual({ type: "solid", color: "canvas" });
    expect(darkRight.padding).toStrictEqual({ top: 12, right: 12, bottom: 12, left: 12 });
    expect(darkRight.stroke).toBeUndefined();
    expect(darkRight.child?.type).toBe("stack");

    const noDividers = unwrapGrid(
      slideGrid({ dividers: "none" }, [
        module({ span: "6x6", fill: "surface", label: "tinted-left" }, p("Tinted")),
        module({ span: "6x6" }, p("Right")),
      ]),
    );
    const tintedLeft = expectBox(noDividers.children[0]?.node);
    expect(tintedLeft.label).toBe("tinted-left");
    expect(tintedLeft.fill).toStrictEqual({ type: "solid", color: "surface" });
    expect(tintedLeft.stroke).toBeUndefined();
    expect(tintedLeft.child?.type).toBe("stack");
  });
});

describe("slideGrid validation failures (Scenario 6)", () => {
  it("throws structured F10Error with astPath for every invalid grid or module input", () => {
    expectF10Error(() => slideGrid([]), "INVALID_VALUE", "modules");
    expectF10Error(() => slideGrid([null, false, undefined]), "INVALID_VALUE", "modules");
    expectF10Error(
      () => slideGrid({ lead: "Missing title" }, [module({}, p("x"))]),
      "INVALID_VALUE",
      "lead",
    );
    expectF10Error(() => module({ span: "0x3" }), "INVALID_VALUE", "span");
    expectF10Error(
      () => Reflect.apply(module, undefined, [{ span: "04x2" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(
      () => Reflect.apply(module, undefined, [{ span: "abc" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(
      () => module({ span: { colSpan: 0, rowSpan: 2 } }),
      "INVALID_VALUE",
      "span.colSpan",
    );
    expectF10Error(
      () => module({ span: { colSpan: 1e20, rowSpan: 1 } }),
      "INVALID_VALUE",
      "span.colSpan",
    );
    expectF10Error(
      () => Reflect.apply(module, undefined, [{ span: "100000000000000000000x1" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(() => module({ col: 1e20 }), "INVALID_VALUE", "col");
    expectF10Error(() => slideGrid([module({ span: "13x2" })]), "INVALID_GRID", "modules[0].span");
    expectF10Error(() => slideGrid([module({ span: "4x7" })]), "INVALID_GRID", "modules[0].span");
    expectF10Error(() => module({ col: -1 }), "INVALID_VALUE", "col");
    expectF10Error(() => module({ row: 1.5 }), "INVALID_VALUE", "row");
    expectF10Error(() => module({ col: Number.NaN }), "INVALID_VALUE", "col");
    expectF10Error(
      () => slideGrid([module({ span: "4x2", col: 9, row: 0 })]),
      "INVALID_GRID",
      "modules[0].col",
    );
    expectF10Error(
      () => slideGrid([module({ span: "4x3", col: 0, row: 4 })]),
      "INVALID_GRID",
      "modules[0].row",
    );
    expectF10Error(
      () =>
        slideGrid([
          module({ span: "6x6", col: 0, row: 0 }),
          module({ span: "6x6", col: 3, row: 0 }),
        ]),
      "INVALID_GRID",
      "modules[1]",
    );
    expectF10Error(
      () => slideGrid([module({ span: "8x6" }), module({ span: "5x6" })]),
      "INVALID_GRID",
      "modules[1]",
    );
    expectF10Error(() => slideGrid({ cols: 0 }, [module({})]), "INVALID_VALUE", "cols");
    expectF10Error(() => slideGrid({ rows: 65 }, [module({})]), "INVALID_VALUE", "rows");
    expectF10Error(
      () => slideGrid({ hairline: { weight: 0 } }, [module({})]),
      "INVALID_VALUE",
      "hairline.weight",
    );
    expectF10Error(() => module({ gap: -2 }), "INVALID_VALUE", "gap");

    // Malformed runtime FlexItemSpec and forged GridModule records fail fast with F10Error.
    expectF10Error(
      () => Reflect.apply(module, undefined, [{}, { node: p("x"), size: null }]),
      "INVALID_VALUE",
      "body.size",
    );
    expectF10Error(
      () => Reflect.apply(module, undefined, [{}, { node: null, size: { type: "auto" } }]),
      "INVALID_VALUE",
      "body.node",
    );
    expectF10Error(
      () => Reflect.apply(module, undefined, [{}, { node: p("x"), size: { type: "bogus" } }]),
      "INVALID_VALUE",
      "body.size.type",
    );
    expectF10Error(
      () =>
        Reflect.apply(module, undefined, [
          {},
          { node: p("x"), size: { type: "flex", weight: "1" } },
        ]),
      "INVALID_VALUE",
      "body.size.weight",
    );
    expectF10Error(
      () => Reflect.apply(slideGrid, undefined, [[{ type: "consultingModule", body: [123] }]]),
      "INVALID_VALUE",
      "modules[0].body[0]",
    );
    expectF10Error(
      () =>
        Reflect.apply(slideGrid, undefined, [[{ type: "consultingModule", body: [], gap: -1 }]]),
      "INVALID_VALUE",
      "modules[0].gap",
    );
    expectF10Error(
      () =>
        Reflect.apply(slideGrid, undefined, [
          [{ type: "consultingModule", body: [], format: "9:9" }],
        ]),
      "INVALID_VALUE",
      "modules[0].format",
    );
    const nullProto: unknown = Object.create(null);
    expectF10Error(
      () => Reflect.apply(slideGrid, undefined, [{ flow: nullProto }, [module({})]]),
      "INVALID_VALUE",
      "flow",
    );
    expectF10Error(
      () => Reflect.apply(slideGrid, undefined, [{ dividers: nullProto }, [module({})]]),
      "INVALID_VALUE",
      "dividers",
    );
  });
});

describe("titleBand modes and module footer anchoring (Scenarios 7 & 9)", () => {
  it("holds fixed 85.5pt (16:9) and 150pt (4:5) titleBand, shrinks under auto, and reclaims full height when unheaded", () => {
    const oneLine = slideGrid(
      { title: "Short title", lead: "Single lead line.", label: "fixed-1" },
      [module({}, p("Body"))],
    );
    const twoLine = slideGrid(
      {
        title:
          "Global enterprise cloud revenue accelerated strongly across North America, EMEA, and APAC regions while disciplined cost controls drove sustainable operating leverage in FY 2026E",
        lead: "Single lead line.",
        label: "fixed-2",
      },
      [module({}, p("Body"))],
    );
    const autoHead = slideGrid({ title: "Short title", titleBand: "auto", label: "auto-1" }, [
      module({}, p("Body")),
    ]);
    const unheaded = slideGrid({ label: "unheaded-1" }, [module({}, p("Body"))]);

    const wideCompiled = compile(
      consultingDocument({
        pages: [
          consultingPage({}, oneLine),
          consultingPage({}, twoLine),
          consultingPage({}, autoHead),
          consultingPage({}, unheaded),
        ],
      }),
    );
    try {
      expect(wideCompiled.diagnostics()).toStrictEqual([]);
      const md1 = wideCompiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const md2 = wideCompiled.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      const md3 = wideCompiled.toMarkdown("layout", { pages: [3], wrappers: "expanded" });
      const md4 = wideCompiled.toMarkdown("layout", { pages: [4], wrappers: "expanded" });

      expect(md1).toContain("| slideTitle | 1L");
      expect(md2).toContain("| slideTitle | 2L");
      expect(md1).toContain("900x85.5pt");
      expect(md2).toContain("900x85.5pt");
      // Both fixed pages put grid at exact height 472.5 - 85.5 = 387pt.
      expect(md1).toContain("900x387pt");
      expect(md2).toContain("900x387pt");
      // Auto header shrinks to 10.5 (titleTop) + 22 (1 line slideTitle) = 32.5pt.
      expect(md3).toContain("900x32.5pt");
      // Unheaded grid gets exact 472.5 - 10.5 = 462pt.
      expect(md4).toContain("900x462pt");
    } finally {
      wideCompiled.dispose();
    }

    const portraitCompiled = compile(
      consultingDocument({
        format: "4:5",
        pages: [
          consultingPage(
            { format: "4:5" },
            slideGrid({ format: "4:5", title: "Portrait fixed", lead: "Lead sentence." }, [
              module({}, p("A")),
            ]),
          ),
          consultingPage(
            { format: "4:5" },
            slideGrid(
              {
                format: "4:5",
                title: "Enterprise software revenue accelerated strongly",
                lead: "Lead sentence.",
              },
              [module({}, p("B"))],
            ),
          ),
          consultingPage(
            { format: "4:5" },
            slideGrid({ format: "4:5", title: "Portrait auto", titleBand: "auto" }, [
              module({}, p("C")),
            ]),
          ),
          consultingPage({ format: "4:5" }, slideGrid({ format: "4:5" }, [module({}, p("D"))])),
        ],
      }),
    );
    try {
      expect(portraitCompiled.diagnostics()).toStrictEqual([]);
      const mdFixed1 = portraitCompiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const mdFixed2 = portraitCompiled.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      const mdAuto = portraitCompiled.toMarkdown("layout", { pages: [3], wrappers: "expanded" });
      const mdFull = portraitCompiled.toMarkdown("layout", { pages: [4], wrappers: "expanded" });
      expect(mdFixed1).toContain("| slideTitle | 1L");
      expect(mdFixed2).toContain("| slideTitle | 2L");
      expect(mdFixed1).toContain("468x150pt");
      expect(mdFixed2).toContain("468x150pt");
      expect(mdFixed1).toContain("468x441pt");
      expect(mdFixed2).toContain("468x441pt");
      // Auto header shrinks to 15 (titleTop) + 30.75 (1 line slideTitle) = 45.75pt (printed as 45.8pt).
      expect(mdAuto).toContain("468x45.8pt");
      expect(mdAuto).toContain("468x535.3pt");
      expect(mdFull).toContain("468x576pt");
    } finally {
      portraitCompiled.dispose();
    }
  });

  it("adds spring(1) before module.footer for all-auto prose and omits spring(1) when a flex child exists", () => {
    const barChart = chart(
      timelineBars({
        categories: ["FY23", "FY24", "FY25", "FY26E"],
        values: [100, 120, 145, 172],
        forecastStart: 3,
        valueFmt: "${:,.0f}",
      }),
    );

    const body = slideGrid({ title: "Footer anchoring" }, [
      module({ span: "6x6", title: "Prose", footer: "Implication: steady margin expansion." }, [
        p("All-auto paragraph content."),
      ]),
      module({ span: "6x6", title: "Chart", footer: "Source: internal model." }, [
        flex(1, barChart),
      ]),
    ]);
    const g = unwrapGrid(body);

    const proseStack = expectStack(expectBox(g.children[0]?.node).child);
    const proseFlexCount = proseStack.children.filter((c) => c.size?.type === "flex").length;
    expect(proseFlexCount).toBe(1);

    const chartStack = expectStack(expectBox(g.children[1]?.node).child);
    const chartFlexItems = chartStack.children.filter((c) => c.size?.type === "flex");
    expect(chartFlexItems).toHaveLength(1);
    expect(chartFlexItems[0]?.node.type).toBe("chart");

    const compiled = compile(consultingDocument({ pages: [consultingPage({}, body)] }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
    } finally {
      compiled.dispose();
    }

    const portraitCompiled = compile(
      consultingDocument({
        format: "4:5",
        pages: [
          consultingPage(
            { format: "4:5" },
            slideGrid({ format: "4:5", title: "Portrait footers" }, [
              module({ span: "12x2", footer: "Prose note" }, [p("Summary insight.")]),
              module({ span: "12x4", footer: "Chart source" }, [flex(1, barChart)]),
            ]),
          ),
        ],
      }),
    );
    try {
      expect(portraitCompiled.diagnostics()).toStrictEqual([]);
      expect(portraitCompiled.summary().canEmitPdf).toBe(true);
    } finally {
      portraitCompiled.dispose();
    }
  });
});
