import { describe, expect, it } from "vitest";

import {
  box,
  chart,
  flex,
  isF10Error,
  linearGradient,
  row,
  text,
  textRun,
  timelineBars,
} from "f10-engine";
import type { BoxSpec, ErrorCode, GridSpec, NodeSpec, StackSpec, TextSpec } from "f10-engine";
import { compile } from "f10-engine/node";

import { createConsulting } from "../src/index.js";

const c = createConsulting();
const c45 = createConsulting("4:5");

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

function expectGrid(node: NodeSpec): GridSpec {
  expect(node.type).toBe("grid");
  if (node.type !== "grid") {
    throw new Error(`expected GridSpec directly from slideGrid, got ${node.type}`);
  }
  return node;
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

function expectText(node: NodeSpec | undefined): TextSpec {
  expect(node?.type).toBe("text");
  if (node?.type !== "text") {
    throw new Error(`expected TextSpec, got ${String(node?.type)}`);
  }
  return node;
}

function buildSparseGrid(dividers: "both" | "vertical" | "horizontal" | "none"): GridSpec {
  return expectGrid(
    c.slideGrid({ dividers, hairline: { weight: 0.75, color: "borderStrong", style: "dashed" } }, [
      c.module({ span: "6x3", col: 0, row: 0 }, c.p("TL")),
      c.module({ span: "6x3", col: 6, row: 0 }, c.p("TR")),
      c.module({ span: "6x3", col: 0, row: 3 }, c.p("BL")),
      // Bottom-right (6,3,6,3) intentionally empty.
    ]),
  );
}

describe("slideGrid auto-flow packing and single-side-owned hairlines", () => {
  it("returns grid NodeSpec directly with exact 0-based rects, single-side strokes, and insets", () => {
    const node = c.slideGrid({ label: "main-grid" }, [
      c.module({ span: "4x5" }, c.p("A")),
      c.module({ span: "4x5" }, c.p("B")),
      c.module({ span: "4x5" }, c.p("C")),
      c.module({ span: "12x1" }, c.p("Footer band")),
    ]);
    const g = expectGrid(node);
    expect(g.label).toBe("main-grid");
    expect(g.colGap).toBe(0);
    expect(g.rowGap).toBe(0);
    expect(g.columns).toHaveLength(12);
    expect(g.rows).toHaveLength(6);

    const rects = g.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]);
    expect(rects).toStrictEqual([
      [0, 0, 4, 5],
      [4, 0, 4, 5],
      [8, 0, 4, 5],
      [0, 5, 12, 1],
    ]);

    const side = { weight: 0.5, color: "borderLight" };
    const [a, b, modC, d] = g.children.map((item) => expectBox(item.node));

    // Only right/bottom strokes, never top/left, never outer grid boundary.
    expect(a?.stroke).toStrictEqual({ right: side, bottom: side });
    expect(b?.stroke).toStrictEqual({ right: side, bottom: side });
    expect(modC?.stroke).toStrictEqual({ bottom: side });
    expect(d?.stroke).toBeUndefined();

    // Divided insets 16.5pt horizontal / 15pt vertical; outer edges flush (0/3/4.5 floor).
    expect(a?.padding).toStrictEqual({ top: 3, right: 16.5, bottom: 15, left: 0 });
    expect(b?.padding).toStrictEqual({ top: 3, right: 16.5, bottom: 15, left: 16.5 });
    expect(modC?.padding).toStrictEqual({ top: 3, right: 0, bottom: 15, left: 16.5 });
    expect(d?.padding).toStrictEqual({ top: 15, right: 0, bottom: 4.5, left: 0 });
  });

  it("tiles asymmetric 7x4 + 5x6 + 7x2 and column-flow 6x3 x 4 layouts", () => {
    const asym = expectGrid(
      c.slideGrid([
        c.module({ span: "7x4" }, c.p("Main")),
        c.module({ span: "5x6" }, c.p("Sidebar")),
        c.module({ span: { colSpan: 7, rowSpan: 2 } }, c.p("Bottom")),
      ]),
    );
    expect(
      asym.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
      [0, 0, 7, 4],
      [7, 0, 5, 6],
      [0, 4, 7, 2],
    ]);
    const side = { weight: 0.5, color: "borderLight" };
    expect(expectBox(asym.children[0]?.node).stroke).toStrictEqual({ right: side, bottom: side });
    expect(expectBox(asym.children[1]?.node).stroke).toBeUndefined();
    expect(expectBox(asym.children[2]?.node).stroke).toStrictEqual({ right: side });

    const colFlow = expectGrid(
      c.slideGrid({ flow: "col" }, [
        c.module({ span: "6x3" }, c.p("1")),
        c.module({ span: "6x3" }, c.p("2")),
        c.module({ span: "6x3" }, c.p("3")),
        c.module({ span: "6x3" }, c.p("4")),
      ]),
    );
    expect(
      colFlow.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
      [0, 0, 6, 3],
      [0, 3, 6, 3],
      [6, 0, 6, 3],
      [6, 3, 6, 3],
    ]);
  });

  it("packs in 3 passes: fully pinned -> partially pinned -> unpinned", () => {
    const g = expectGrid(
      c.slideGrid([
        c.module({ span: "6x6" }, c.p("Auto flows right")),
        c.module({ span: "6x6", col: 0, row: 0 }, c.p("Pinned left")),
      ]),
    );
    expect(
      g.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
      [6, 0, 6, 6],
      [0, 0, 6, 6],
    ]);

    const rowPartial = expectGrid(
      c.slideGrid([
        c.module({ span: "12x3" }, c.p("Unpinned flows below")),
        c.module({ span: "12x3", row: 0 }, c.p("Row-pinned top")),
      ]),
    );
    expect(
      rowPartial.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
      [0, 3, 12, 3],
      [0, 0, 12, 3],
    ]);

    const colPartial = expectGrid(
      c.slideGrid([
        c.module({ span: "6x6" }, c.p("Unpinned flows right")),
        c.module({ span: "6x6", col: 0 }, c.p("Col-pinned left")),
      ]),
    );
    expect(
      colPartial.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
      [6, 0, 6, 6],
      [0, 0, 6, 6],
    ]);

    const allThreeTiers = expectGrid(
      c.slideGrid([
        c.module({ span: "4x3" }, c.p("Unpinned")),
        c.module({ span: "4x3", row: 0 }, c.p("Partial row 0")),
        c.module({ span: "4x3", col: 0, row: 0 }, c.p("Fully pinned (0,0)")),
      ]),
    );
    expect(
      allThreeTiers.children.map((item) => [item.col, item.row, item.colSpan, item.rowSpan]),
    ).toStrictEqual([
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

  it("applies bound 4:5 kit profile to modules automatically and defaults omitted span to full grid", () => {
    const g = expectGrid(
      c45.slideGrid({ cols: 4, rows: 2 }, [
        c45.module({ title: "Heading" }, [c45.p("One"), c45.p("Two")]),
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

describe("scoped theme / fill hairline isolation", () => {
  it("isolates hairline stroke on an outer theme-less box and applies tintedCardPadding inside", () => {
    const gridBody = c.slideGrid([
      c.module(
        { span: "4x6", theme: "dark", fill: "canvas", label: "dark-mod" },
        c.p("Dark insight"),
      ),
      c.module({ span: "4x6", fill: "surface", padding: 18 }, c.p("Custom pad")),
      c.module({ span: "4x6" }, c.p("Plain neighbor")),
    ]);
    const g = expectGrid(gridBody);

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

    const compiled = compile(
      c.document({ pages: [c.page({ title: "Scoped card demo" }, gridBody)] }),
    );
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
      expect(compiled.emitPdf().byteLength).toBeGreaterThan(100);
    } finally {
      compiled.dispose();
    }
  });

  it("emits a single box for tinted or themed modules when no hairline stroke is owned", () => {
    const rightmost = expectGrid(
      c.slideGrid([
        c.module({ span: "6x6" }, c.p("Left plain")),
        c.module(
          { span: "6x6", theme: "dark", fill: "canvas", label: "dark-right" },
          c.p("Right dark"),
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

    const noDividers = expectGrid(
      c.slideGrid({ dividers: "none" }, [
        c.module({ span: "6x6", fill: "surface", label: "tinted-left" }, c.p("Tinted")),
        c.module({ span: "6x6" }, c.p("Right")),
      ]),
    );
    const tintedLeft = expectBox(noDividers.children[0]?.node);
    expect(tintedLeft.label).toBe("tinted-left");
    expect(tintedLeft.fill).toStrictEqual({ type: "solid", color: "surface" });
    expect(tintedLeft.stroke).toBeUndefined();
    expect(tintedLeft.child?.type).toBe("stack");
  });
});

describe("slideGrid validation failures", () => {
  it("throws structured F10Error with astPath for every invalid grid or module input", () => {
    expectF10Error(() => c.slideGrid([]), "INVALID_VALUE", "modules");
    expectF10Error(() => c.slideGrid([null, false, undefined]), "INVALID_VALUE", "modules");
    expectF10Error(() => c.module({ span: "0x3" }), "INVALID_VALUE", "span");
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{ span: "04x2" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{ span: "abc" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(
      () => c.module({ span: { colSpan: 0, rowSpan: 2 } }),
      "INVALID_VALUE",
      "span.colSpan",
    );
    expectF10Error(
      () => c.module({ span: { colSpan: 1e20, rowSpan: 1 } }),
      "INVALID_VALUE",
      "span.colSpan",
    );
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{ span: "100000000000000000000x1" }]),
      "INVALID_VALUE",
      "span",
    );
    expectF10Error(() => c.module({ col: 1e20 }), "INVALID_VALUE", "col");
    expectF10Error(
      () => c.slideGrid([c.module({ span: "13x2" })]),
      "INVALID_GRID",
      "modules[0].span",
    );
    expectF10Error(
      () => c.slideGrid([c.module({ span: "4x7" })]),
      "INVALID_GRID",
      "modules[0].span",
    );
    expectF10Error(() => c.module({ col: -1 }), "INVALID_VALUE", "col");
    expectF10Error(() => c.module({ row: 1.5 }), "INVALID_VALUE", "row");
    expectF10Error(() => c.module({ col: Number.NaN }), "INVALID_VALUE", "col");
    expectF10Error(
      () => c.slideGrid([c.module({ span: "4x2", col: 9, row: 0 })]),
      "INVALID_GRID",
      "modules[0].col",
    );
    expectF10Error(
      () => c.slideGrid([c.module({ span: "4x3", col: 0, row: 4 })]),
      "INVALID_GRID",
      "modules[0].row",
    );
    expectF10Error(
      () =>
        c.slideGrid([
          c.module({ span: "6x6", col: 0, row: 0 }),
          c.module({ span: "6x6", col: 3, row: 0 }),
        ]),
      "INVALID_GRID",
      "modules[1]",
    );
    expectF10Error(
      () => c.slideGrid([c.module({ span: "8x6" }), c.module({ span: "5x6" })]),
      "INVALID_GRID",
      "modules[1]",
    );
    expectF10Error(() => c.slideGrid({ cols: 0 }, [c.module({})]), "INVALID_VALUE", "cols");
    expectF10Error(() => c.slideGrid({ rows: 65 }, [c.module({})]), "INVALID_VALUE", "rows");
    expectF10Error(
      () => c.slideGrid({ hairline: { weight: 0 } }, [c.module({})]),
      "INVALID_VALUE",
      "hairline.weight",
    );
    expectF10Error(() => c.module({ gap: -2 }), "INVALID_VALUE", "gap");
    expectF10Error(() => c.module({ tag: "   " }), "INVALID_VALUE", "tag");
    expectF10Error(() => c.module({ footer: "   " }), "INVALID_VALUE", "footer");
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{ footer: { foo: 1 } }]),
      "INVALID_VALUE",
      "footer",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.module, undefined, [
          { footer: { type: "text", text: "hybrid", textStyle: "cardFooter" } },
        ]),
      "INVALID_VALUE",
      "footer.type",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.module, undefined, [
          { footer: [{ type: "text", text: "hybrid", textStyle: "cardFooter" }] },
        ]),
      "INVALID_VALUE",
      "footer[0]",
    );
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{ footer: { type: "sticker", runs: [] } }]),
      "INVALID_VALUE",
      "footer.type",
    );

    // Malformed runtime FlexItemSpec and forged GridModule records fail fast with F10Error.
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{}, { node: c.p("x"), size: null }]),
      "INVALID_VALUE",
      "body.size",
    );
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{}, { node: null, size: { type: "auto" } }]),
      "INVALID_VALUE",
      "body.node",
    );
    expectF10Error(
      () => Reflect.apply(c.module, undefined, [{}, { node: c.p("x"), size: { type: "bogus" } }]),
      "INVALID_VALUE",
      "body.size.type",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.module, undefined, [
          {},
          { node: c.p("x"), size: { type: "flex", weight: "1" } },
        ]),
      "INVALID_VALUE",
      "body.size.weight",
    );
    expectF10Error(
      () => Reflect.apply(c.slideGrid, undefined, [[{ type: "consultingModule", body: [123] }]]),
      "INVALID_VALUE",
      "modules[0].body[0]",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.slideGrid, undefined, [[{ type: "consultingModule", body: [], gap: -1 }]]),
      "INVALID_VALUE",
      "modules[0].gap",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.slideGrid, undefined, [[{ type: "consultingModule", body: [], tag: "" }]]),
      "INVALID_VALUE",
      "modules[0].tag",
    );
    expectF10Error(
      () =>
        Reflect.apply(c.slideGrid, undefined, [
          [
            {
              type: "consultingModule",
              body: [],
              footer: { type: "text", text: "x", textStyle: "cardFooter" },
            },
          ],
        ]),
      "INVALID_VALUE",
      "modules[0].footer.type",
    );
    const nullProto: unknown = Object.create(null);
    expectF10Error(
      () => Reflect.apply(c.slideGrid, undefined, [{ flow: nullProto }, [c.module({})]]),
      "INVALID_VALUE",
      "flow",
    );
    expectF10Error(
      () => Reflect.apply(c.slideGrid, undefined, [{ dividers: nullProto }, [c.module({})]]),
      "INVALID_VALUE",
      "dividers",
    );

    // Inherited prototype `fill`/`theme`/`padding`/`label` on module() options are ignored.
    const inheritedModOpts: unknown = Object.create({
      fill: "surface",
      theme: "dark",
      padding: 20,
      label: "polluted",
    });
    const parsedMod: unknown = Reflect.apply(c.module, undefined, [inheritedModOpts]);
    expect(parsedMod).toStrictEqual({
      type: "consultingModule",
      body: [],
    });

    // Inherited prototype options on slideGrid() are ignored.
    const inheritedGridOpts: unknown = Object.create({ label: "polluted", cols: 4 });
    const parsedGrid: unknown = Reflect.apply(c.slideGrid, undefined, [
      inheritedGridOpts,
      [c.module({})],
    ]);
    expect(typeof parsedGrid === "object" && parsedGrid !== null).toBe(true);
    if (typeof parsedGrid === "object" && parsedGrid !== null) {
      expect(Reflect.get(parsedGrid, "label")).toBeUndefined();
      const cols: unknown = Reflect.get(parsedGrid, "columns");
      expect(Array.isArray(cols) && cols.length).toBe(12);
    }
  });
});

describe("page titleBand, module.tag, and module.footer (Scenarios 4 & 8)", () => {
  it("holds fixed 85.5pt (16:9) and 150pt (4:5) titleBand, shrinks under auto, and gives full containerHeight when unheaded", () => {
    const body = () => c.slideGrid([c.module({}, c.p("Body"))]);
    const wideCompiled = compile(
      c.document({
        pages: [
          c.page({ title: "Short title", lead: "Single lead line.", label: "fixed-1" }, body()),
          c.page(
            {
              title:
                "Global enterprise cloud revenue accelerated strongly across North America, EMEA, and APAC regions while disciplined cost controls drove sustainable operating leverage in FY 2026E",
              lead: "Single lead line.",
              label: "fixed-2",
            },
            body(),
          ),
          c.page({ title: "Short title", titleBand: "auto", label: "auto-1" }, body()),
          c.page({ label: "unheaded-1" }, body()),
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
      // Unheaded grid receives full containerHeight 472.5pt (zero wrapper top inset).
      expect(md4).toContain("900x472.5pt");
    } finally {
      wideCompiled.dispose();
    }

    const portraitCompiled = compile(
      c45.document({
        pages: [
          c45.page(
            { title: "Portrait fixed", lead: "Lead sentence." },
            c45.slideGrid([c45.module({}, c45.p("A"))]),
          ),
          c45.page(
            {
              title: "Enterprise software revenue accelerated strongly",
              lead: "Lead sentence.",
            },
            c45.slideGrid([c45.module({}, c45.p("B"))]),
          ),
          c45.page(
            { title: "Portrait auto", titleBand: "auto" },
            c45.slideGrid([c45.module({}, c45.p("C"))]),
          ),
          c45.page({}, c45.slideGrid([c45.module({}, c45.p("D"))])),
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
      // Unheaded portrait grid receives full containerHeight 591pt.
      expect(mdFull).toContain("468x591pt");
    } finally {
      portraitCompiled.dispose();
    }
  });

  it("renders module.tag uppercased with financial rules and calibrated gaps (Scenario 8)", () => {
    const g16 = expectGrid(
      c.slideGrid([
        c.module({ span: "4x6", tag: "exhibit 1 · fy 2026e $/sh", title: "Title" }, c.p("Body")),
        c.module({ span: "4x6", tag: "exhibit 2", subtitle: "Subtitle only" }, c.p("Body")),
        c.module({ span: "4x6", tag: "exhibit 3" }, c.p("Body only")),
      ]),
    );
    const s0 = expectStack(expectBox(g16.children[0]?.node).child);
    const tag0 = expectText(s0.children[0]?.node);
    expect(tag0.textStyle).toBe("tracker");
    expect(tag0.runs).toStrictEqual([
      { type: "text", text: "EXHIBIT 1 · FY\u00A02026E $\u2060/\u2060SH" },
    ]);
    // exhibitHeader = 2pt before title
    expect(expectBox(s0.children[1]?.node).height).toBe(2);
    expect(expectText(s0.children[2]?.node).textStyle).toBe("moduleTitle");

    const s1 = expectStack(expectBox(g16.children[1]?.node).child);
    // moduleTitleToSubtitle = 1.5pt before subtitle alone
    expect(expectBox(s1.children[1]?.node).height).toBe(1.5);
    expect(expectText(s1.children[2]?.node).textStyle).toBe("subtitle");

    const s2 = expectStack(expectBox(g16.children[2]?.node).child);
    // moduleTitleToBody = 12.5pt before body alone
    expect(expectBox(s2.children[1]?.node).height).toBe(12.5);

    const g45 = expectGrid(
      c45.slideGrid([
        c45.module({ span: "12x3", tag: "exhibit a", title: "Portrait title" }, c45.p("Body")),
        c45.module({ span: "12x3", tag: "exhibit b" }, c45.p("Body")),
      ]),
    );
    expect(
      expectBox(expectStack(expectBox(g45.children[0]?.node).child).children[1]?.node).height,
    ).toBe(2.5);
    expect(
      expectBox(expectStack(expectBox(g45.children[1]?.node).child).children[1]?.node).height,
    ).toBe(6.5);

    const compiled = compile(c.document({ pages: [c.page({ title: "Tags" }, g16)] }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
    } finally {
      compiled.dispose();
    }
  });

  it("supports inline and NodeSpec module.footer with conditional spring(1) anchoring (Scenario 8)", () => {
    const barChart = chart(
      timelineBars({
        categories: ["FY23", "FY24", "FY25", "FY26E"],
        values: [100, 120, 145, 172],
        forecastStart: 3,
        valueFmt: "${:,.0f}",
      }),
    );

    const legendRow = row({ gap: 8, valign: "center", label: "legend-footer" }, [
      box({ width: 6, height: 6, fill: "actual" }),
      text("cardFooter", "Actual"),
      box({ width: 6, height: 6, fill: "forecast" }),
      text("cardFooter", "Forecast"),
    ]);

    const body = c.slideGrid([
      c.module({ span: "4x6", title: "Prose", footer: textRun("Inline textRun footer.") }, [
        c.p("All-auto paragraph content."),
      ]),
      c.module({ span: "4x6", title: "Node Footer Auto", footer: legendRow }, [
        c.p("All-auto body with custom row footer."),
      ]),
      c.module({ span: "4x6", title: "Chart Node Footer", footer: text("source", "Node text") }, [
        flex(1, barChart),
      ]),
    ]);
    const g = expectGrid(body);

    const proseStack = expectStack(expectBox(g.children[0]?.node).child);
    expect(proseStack.children.filter((item) => item.size?.type === "flex")).toHaveLength(1);
    const proseFooterBox = expectBox(proseStack.children[proseStack.children.length - 1]?.node);
    expect(proseFooterBox.stroke).toStrictEqual({ top: { weight: 0.5, color: "borderStrong" } });
    expect(proseFooterBox.padding).toStrictEqual({ top: 5.25, right: 0, bottom: 0, left: 0 });
    expect(expectText(proseFooterBox.child).textStyle).toBe("cardFooter");

    const rowFooterStack = expectStack(expectBox(g.children[1]?.node).child);
    // cardFooterMinGap = 9pt before spring(1) and footer box
    expect(
      expectBox(rowFooterStack.children[rowFooterStack.children.length - 3]?.node).height,
    ).toBe(9);
    expect(rowFooterStack.children[rowFooterStack.children.length - 2]?.size).toStrictEqual({
      type: "flex",
      weight: 1,
    });
    const rowFooterBox = expectBox(
      rowFooterStack.children[rowFooterStack.children.length - 1]?.node,
    );
    expect(rowFooterBox.stroke).toStrictEqual({ top: { weight: 0.5, color: "borderStrong" } });
    expect(rowFooterBox.child?.label).toBe("legend-footer");

    const chartStack = expectStack(expectBox(g.children[2]?.node).child);
    const chartFlexItems = chartStack.children.filter((item) => item.size?.type === "flex");
    expect(chartFlexItems).toHaveLength(1);
    expect(chartFlexItems[0]?.node.type).toBe("chart");
    const chartFooterBox = expectBox(chartStack.children[chartStack.children.length - 1]?.node);
    expect(expectText(chartFooterBox.child).textStyle).toBe("source");

    const compiled = compile(c.document({ pages: [c.page({ title: "Footer anchoring" }, body)] }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
    } finally {
      compiled.dispose();
    }

    const portraitCompiled = compile(
      c45.document({
        pages: [
          c45.page(
            { title: "Portrait footers" },
            c45.slideGrid([
              c45.module({ span: "12x2", footer: "Prose note" }, [c45.p("Summary insight.")]),
              c45.module({ span: "12x4", footer: legendRow }, [flex(1, barChart)]),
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

  it('defaults themed module fill to "canvas" in slideGrid while keeping DTO fill undefined and honoring overrides (Scenario 9)', () => {
    const darkMod = c.module({ span: "6x6", theme: "dark", label: "dark-mod" }, c.p("Dark"));
    // GridModule DTO omits `fill` when caller did not specify it.
    expect(darkMod.fill).toBeUndefined();
    expect(Object.hasOwn(darkMod, "fill")).toBe(false);

    const expectedPad = {
      top: c.profile.tintedCardPadding,
      right: c.profile.tintedCardPadding,
      bottom: c.profile.tintedCardPadding,
      left: c.profile.tintedCardPadding,
    };

    // 1. Solo themed module (no neighbor hairline stroke isolation).
    const soloGrid = expectGrid(c.slideGrid([darkMod]));
    const soloBox = expectBox(soloGrid.children[0]?.node);
    expect(soloBox.label).toBe("dark-mod");
    expect(soloBox.theme).toBe("dark");
    expect(soloBox.fill).toStrictEqual({ type: "solid", color: "canvas" });
    expect(soloBox.padding).toStrictEqual(expectedPad);
    expect(soloBox.stroke).toBeUndefined();

    // 2. Themed module with adjacent neighbor (hairline stroke isolation on outer box, fill on inner box).
    const isoGrid = expectGrid(
      c.slideGrid([darkMod, c.module({ span: "6x6", label: "plain-mod" }, c.p("Plain"))]),
    );
    const isoOuter = expectBox(isoGrid.children[0]?.node);
    expect(isoOuter.label).toBe("dark-mod");
    expect(isoOuter.stroke).toBeDefined();
    expect(isoOuter.theme).toBeUndefined();
    expect(isoOuter.fill).toBeUndefined();
    const isoInner = expectBox(isoOuter.child);
    expect(isoInner.theme).toBe("dark");
    expect(isoInner.fill).toStrictEqual({ type: "solid", color: "canvas" });
    expect(isoInner.padding).toStrictEqual(expectedPad);
    expect(isoInner.align).toBe("stretch");
    expect(isoInner.valign).toBe("stretch");

    // Plain unthemed module omits `fill` and `theme`.
    const plainBox = expectBox(isoGrid.children[1]?.node);
    expect(plainBox.theme).toBeUndefined();
    expect(plainBox.fill).toBeUndefined();

    // 3. Explicit solid and linearGradient `fill` override the `"canvas"` default.
    const grad = linearGradient({
      start: { x: 0, y: 0 },
      end: { x: 1, y: 1 },
      stops: [
        { offset: 0, color: "canvas" },
        { offset: 1, color: "surface" },
      ],
    });
    const overrideGrid = expectGrid(
      c.slideGrid([
        c.module({ span: "6x6", theme: "dark", fill: "surface" }, c.p("Solid")),
        c.module({ span: "6x6", theme: "dark", fill: grad }, c.p("Grad")),
      ]),
    );
    const solidInner = expectBox(expectBox(overrideGrid.children[0]?.node).child);
    expect(solidInner.theme).toBe("dark");
    expect(solidInner.fill).toStrictEqual({ type: "solid", color: "surface" });
    const gradBox = expectBox(overrideGrid.children[1]?.node);
    expect(gradBox.theme).toBe("dark");
    expect(gradBox.fill).toStrictEqual(grad);

    // 4. Raw core `box({ theme })` remains transparent (fill omitted).
    const rawCoreBox = box({ theme: "dark" }, c.p("Raw"));
    expect(rawCoreBox.fill).toBeUndefined();

    // 5. Runtime `fill: null` forwards to core `box()` and fails with INVALID_VALUE (plain and themed).
    const plainNullMod: unknown = Reflect.apply(c.module, undefined, [
      { span: "6x6", fill: null },
      c.p("Plain"),
    ]);
    expectF10Error(
      () => Reflect.apply(c.slideGrid, undefined, [[plainNullMod]]),
      "INVALID_VALUE",
      "fill",
    );

    const themedNullMod: unknown = Reflect.apply(c.module, undefined, [
      { span: "6x6", theme: "dark", fill: null },
      c.p("Dark"),
    ]);
    expectF10Error(
      () => Reflect.apply(c.slideGrid, undefined, [[themedNullMod]]),
      "INVALID_VALUE",
      "fill",
    );
  });
});
