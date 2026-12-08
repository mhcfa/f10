import { describe, expect, it } from "vitest";

import {
  box,
  callout,
  chart,
  exhibit,
  extendTheme,
  flex,
  isF10Error,
  linearGradient,
  lineSeries,
  link,
  multiScenarioLines,
  pageRef,
  referenceLine,
  stack,
  strong,
  text,
  timelineBars,
} from "f10-engine";
import type { ErrorCode, Maybe, NodeSpec, TextSpec } from "f10-engine";
import { compile } from "f10-engine/node";

import type { BulletItemInput } from "../src/index.js";
import { createConsulting } from "../src/index.js";

const c = createConsulting();
const c45 = createConsulting("4:5");

function makeTocEntries(count: number) {
  return Array.from({ length: count }, (_, idx) => ({
    title: `Section ${String(idx + 1)}`,
    target: `sec-${String(idx + 1)}`,
  }));
}

function extractTocColumnStacks(node: NodeSpec) {
  expect(node.type).toBe("box");
  if (node.type !== "box" || node.child?.type !== "row") {
    throw new Error("expected box -> row for multi-column toc");
  }
  return {
    rowGap: node.child.gap,
    valign: node.child.valign,
    columns: node.child.children.map((slot) => {
      expect(slot.size).toStrictEqual({ type: "flex", weight: 1 });
      expect(slot.node.type).toBe("stack");
      if (slot.node.type !== "stack") {
        throw new Error("expected stack column");
      }
      return slot.node;
    }),
  };
}

function tocColumnEntryNumbers(colStack: {
  readonly children: readonly { readonly node: NodeSpec }[];
}) {
  return colStack.children.slice(1).map((item) => {
    const rowBox = item.node;
    if (rowBox.type !== "box" || rowBox.child?.type !== "row") {
      throw new Error("expected entry row box");
    }
    const numBox = rowBox.child.children[0]?.node;
    if (numBox?.type !== "box" || numBox.child?.type !== "text") {
      throw new Error("expected tocNum text");
    }
    const firstRun = numBox.child.runs[0];
    return firstRun?.type === "text" ? firstRun.text : "";
  });
}

function expectF10Error(fn: () => unknown, code: ErrorCode, astPath?: string): void {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(isF10Error(caught)).toBe(true);
  if (isF10Error(caught)) {
    expect(caught.code).toBe(code);
    if (astPath !== undefined) {
      expect(caught.astPath).toBe(astPath);
    }
  }
}

function expectInvalidValue(fn: () => unknown, astPath?: string): void {
  expectF10Error(fn, "INVALID_VALUE", astPath);
}

function expectText(node: NodeSpec | undefined): TextSpec {
  expect(node?.type).toBe("text");
  if (node?.type !== "text") {
    throw new Error(`expected TextSpec, got ${String(node?.type)}`);
  }
  return node;
}

function collectNodeTypes(node: NodeSpec, out: string[] = []): string[] {
  out.push(node.type);
  switch (node.type) {
    case "box":
      if (node.child !== undefined) collectNodeTypes(node.child, out);
      break;
    case "stack":
    case "row":
      for (const item of node.children) collectNodeTypes(item.node, out);
      break;
    case "grid":
      for (const item of node.children) collectNodeTypes(item.node, out);
      break;
    case "layer":
      for (const item of node.children) collectNodeTypes(item.node, out);
      break;
    default:
      break;
  }
  return out;
}

describe("hero and clickable toc bodies (Scenarios 4 & 9)", () => {
  it("uses 0.85/1.15 optical springs, row meta on 16:9, stack meta on 4:5, and compiles all variants", () => {
    const cover16x9 = c.hero({
      eyebrow: "equity research · q4 2026",
      title: "Acme Corp Strategic Review",
      rule: "accent",
      subtitle: "Long-term revenue durability and +$4.2B FCF inflection.",
      byline: { author: ["A. Chen", "M. Patel"], date: "December 2026" },
      meta: [
        { label: "ticker", value: "ACME" },
        { label: "rating", value: "Outperform" },
        { label: "target", value: "$145/sh" },
        { label: "horizon", value: "FY 2026E" },
      ],
      note: [strong("Note:"), " Prepared for institutional investors only."],
    });
    expect(cover16x9.type).toBe("stack");
    if (cover16x9.type === "stack") {
      expect(cover16x9.children[0]?.size).toStrictEqual({ type: "flex", weight: 0.85 });
      expect(cover16x9.children[2]?.size).toStrictEqual({ type: "flex", weight: 1.15 });
    }
    expect(collectNodeTypes(cover16x9)).toContain("row");

    const cover4x5 = c45.hero({
      eyebrow: "briefing",
      title: "Portrait Cover",
      meta: [
        { label: "ticker", value: "ACME" },
        { label: "target", value: "$145/sh" },
      ],
    });
    expect(collectNodeTypes(cover4x5)).not.toContain("row");

    const divider = c.hero({
      numeral: "01",
      title: "Executive Summary",
      titleScale: "section",
      valign: "top",
    });
    expect(divider.type).toBe("box");

    const closing = c.hero({
      align: "center",
      valign: "center",
      title: "Thank you",
      subtitle: "Questions & discussion",
    });
    expect(closing.type).toBe("stack");
    if (closing.type === "stack") {
      expect(closing.children[0]?.size).toStrictEqual({ type: "flex", weight: 1 });
      expect(closing.children[2]?.size).toStrictEqual({ type: "flex", weight: 1 });
    }

    const compiledWide = compile(
      c.document({
        pages: [
          c.page({}, cover16x9),
          c.page({ id: "sec-1", theme: "dark" }, divider),
          c.page({ id: "close" }, closing),
        ],
      }),
    );
    try {
      expect(compiledWide.diagnostics()).toStrictEqual([]);
      expect(compiledWide.summary().canEmitPdf).toBe(true);
    } finally {
      compiledWide.dispose();
    }

    const compiledPortrait = compile(
      c45.document({
        pages: [c45.page({}, cover4x5)],
      }),
    );
    try {
      expect(compiledPortrait.diagnostics()).toStrictEqual([]);
    } finally {
      compiledPortrait.dispose();
    }
  });

  it("allows 5+ hero.meta entries without artificial cap and relies on Pass 3 OVERFLOW when too wide (Scenario 9)", () => {
    const fiveMetaFit = c.hero({
      title: "Five Meta Cover",
      meta: [
        { label: "ticker", value: "ACME" },
        { label: "price", value: "$118" },
        { label: "target", value: "$145" },
        { label: "rating", value: "Buy" },
        { label: "mcap", value: "$14B" },
      ],
    });
    const sixMetaStacked = c45.hero({
      title: "Six Meta Portrait",
      meta: [
        { label: "ticker", value: "ACME" },
        { label: "price", value: "$118" },
        { label: "target", value: "$145" },
        { label: "rating", value: "Buy" },
        { label: "mcap", value: "$14B" },
        { label: "ev", value: "$15B" },
      ],
    });

    const wideFit = compile(c.document({ pages: [c.page({}, fiveMetaFit)] }));
    try {
      expect(wideFit.diagnostics()).toStrictEqual([]);
    } finally {
      wideFit.dispose();
    }

    const portraitFit = compile(c45.document({ pages: [c45.page({}, sixMetaStacked)] }));
    try {
      expect(portraitFit.diagnostics()).toStrictEqual([]);
    } finally {
      portraitFit.dispose();
    }

    const tooWideMeta = c.hero({
      title: "Overflowing Meta Cover",
      meta: Array.from({ length: 8 }, (_, idx) => ({
        label: `metric ${String(idx + 1)}`,
        value: `Long Value Label ${String(idx + 1)}`,
      })),
    });
    const wideOverflow = compile(c.document({ pages: [c.page({}, tooWideMeta)] }));
    try {
      expect(wideOverflow.diagnostics().some((d) => d.code === "OVERFLOW")).toBe(true);
    } finally {
      wideOverflow.dispose();
    }
  });

  it("generates clickable #target internal links and pageRef numbers in toc with tocTop padding", () => {
    const tocBody = c.toc(
      {
        columns: { number: "sec", section: "topic", page: "pg" },
        label: "main-toc",
      },
      [
        { title: "Executive summary", target: "sec-exec" },
        { number: "A1", title: ["Appendix ", strong("FY 2026E")], target: "sec-app" },
        false,
        null,
      ],
    );
    expect(tocBody.type).toBe("box");
    if (tocBody.type === "box") {
      expect(tocBody.padding).toStrictEqual({ top: 3, right: 0, bottom: 0, left: 0 });
      expect(tocBody.label).toBe("main-toc");
    }
    const json = JSON.stringify(tocBody);
    expect(json).toContain('"#sec-exec"');
    expect(json).toContain('"targetId":"sec-exec"');
    expect(json).toContain('"#sec-app"');
    expect(json).toContain('"targetId":"sec-app"');
    expect(json).toContain('"01"');
    expect(json).toContain('"A1"');

    const unheadedToc = c.toc([{ title: "Only section", target: "sec-exec" }]);
    const autoToc = c.toc([{ title: "Only section", target: "sec-exec" }]);

    const compiled = compile(
      c.document({
        pages: [
          c.page(
            {
              title: "Contents",
              lead: "Navigate directly to each section.",
            },
            tocBody,
          ),
          c.page({}, unheadedToc),
          c.page({ title: "Auto contents", titleBand: "auto" }, autoToc),
          c.page({ id: "sec-exec" }, c.slideGrid([c.module({}, c.p("Exec"))])),
          c.page({ id: "sec-app", pageNumber: "A-1" }, c.slideGrid([c.module({}, c.p("App"))])),
        ],
      }),
    );
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
      const mdFixed = compiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const mdUnheaded = compiled.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      const mdAuto = compiled.toMarkdown("layout", { pages: [3], wrappers: "expanded" });
      expect(mdFixed).toContain("900x85.5pt");
      expect(mdFixed).toContain("900x387pt");
      expect(mdUnheaded).toContain("900x472.5pt");
      expect(mdAuto).toContain("900x32.5pt");
      expect(mdFixed).toContain("A-1");
      const pdf = compiled.emitPdf();
      expect(new TextDecoder().decode(pdf.subarray(0, 8))).toBe("%PDF-1.7");
    } finally {
      compiled.dispose();
    }

    const portraitToc = c45.toc([
      { title: "Overview", target: "p-ov" },
      { title: "Appendix", target: "p-app" },
    ]);
    expect(portraitToc.type).toBe("box");
    if (portraitToc.type === "box") {
      expect(portraitToc.padding).toStrictEqual({ top: 4.5, right: 0, bottom: 0, left: 0 });
    }
    const portraitTocCompiled = compile(
      c45.document({
        pages: [
          c45.page({ title: "Contents" }, portraitToc),
          c45.page({ id: "p-ov" }, c45.slideGrid([c45.module({}, c45.p("Overview"))])),
          c45.page(
            { id: "p-app", pageNumber: "A-1" },
            c45.slideGrid([c45.module({}, c45.p("Appendix"))]),
          ),
        ],
      }),
    );
    try {
      expect(portraitTocCompiled.diagnostics()).toStrictEqual([]);
      const mdPortraitToc = portraitTocCompiled.toMarkdown("layout", {
        pages: [1],
        wrappers: "expanded",
      });
      expect(mdPortraitToc).toContain("468x150pt");
      expect(mdPortraitToc).toContain("468x441pt");
      expect(mdPortraitToc).toContain("A-1");
    } finally {
      portraitTocCompiled.dispose();
    }
  });

  it("fails fast with structured F10Error on invalid hero and toc inputs", () => {
    expectInvalidValue(() => c.hero({}), "hero");
    expectInvalidValue(() => c.hero({ rule: "accent" }), "hero");
    expectInvalidValue(() => c.hero({ title: "Ok", meta: [] }), "meta");
    expectInvalidValue(() => c.hero({ byline: {} }), "byline");
    expectInvalidValue(
      () => c.hero({ byline: { author: [], date: "December 2026" } }),
      "byline.author",
    );
    expectInvalidValue(() => c.hero({ eyebrow: "  " }), "eyebrow");
    expectInvalidValue(
      () => Reflect.apply(c.hero, undefined, [{ title: "Ok", valign: "bottom" }]),
      "valign",
    );
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(c.hero, undefined, [{ title: "Ok", align: nullProto }]),
      "align",
    );

    expectInvalidValue(() => c.toc([]), "entries");
    expectInvalidValue(() => c.toc([null, false]), "entries");
    expectInvalidValue(
      () => c.toc([{ title: link("https://example.com", "Nested"), target: "p1" }]),
      "entries[0].title[0]",
    );
    expectInvalidValue(
      () => c.toc([{ title: strong(link("https://example.com", "Deep")), target: "p1" }]),
      "entries[0].title[0].runs[0]",
    );
    expectInvalidValue(() => c.toc([{ title: "Sec", target: "#p1" }]), "entries[0].target");
    expectInvalidValue(() => c.toc([{ title: "Sec", target: "has space" }]), "entries[0].target");
    expectInvalidValue(() => c.toc([{ title: "Sec", target: "" }]), "entries[0].target");
    expectF10Error(
      () => c.toc([{ title: "Sec", target: "bad\nid" }]),
      "CONTROL_CHARACTER",
      "entries[0].target",
    );
    expectF10Error(
      () => c.toc([{ title: "Sec", target: "bad\u007fid" }]),
      "CONTROL_CHARACTER",
      "entries[0].target",
    );

    // Scenario 9: invalid `cols` and `colGap` (including eager `colGap` validation at `cols: 1` / omitted).
    const singleEntry = [{ title: "Overview", target: "p1" }];
    for (const badCols of [0, -1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, "2", null, true]) {
      expectInvalidValue(
        () => Reflect.apply(c.toc, undefined, [{ cols: badCols }, singleEntry]),
        "cols",
      );
    }
    for (const badGap of [-1, -0.01, Number.NaN, Number.POSITIVE_INFINITY, "12", null, true]) {
      expectInvalidValue(
        () => Reflect.apply(c.toc, undefined, [{ colGap: badGap }, singleEntry]),
        "colGap",
      );
      expectInvalidValue(
        () => Reflect.apply(c.toc, undefined, [{ cols: 1, colGap: badGap }, singleEntry]),
        "colGap",
      );
      // Even when `cols` clamps to 1 (single entry), `colGap` is validated eagerly.
      expectInvalidValue(
        () => Reflect.apply(c.toc, undefined, [{ cols: 3, colGap: badGap }, singleEntry]),
        "colGap",
      );
    }
  });

  it("balances multi-column toc entries column-first with distinct headers, clamping, and single-column parity (Scenario 8)", () => {
    // 1. Omitted `cols` and `cols: 1` emit identical `box -> stack` (no superfluous 1-child `row`).
    const fourEntries = makeTocEntries(4);
    const defaultToc = c.toc({ label: "toc-1" }, fourEntries);
    const explicitOneToc = c.toc({ cols: 1, label: "toc-1" }, fourEntries);
    expect(explicitOneToc).toStrictEqual(defaultToc);
    expect(defaultToc.type).toBe("box");
    if (defaultToc.type === "box") {
      expect(defaultToc.child?.type).toBe("stack");
    }

    // 2. `cols: 3` with 7 entries splits balanced column-first: 3, 2, 2 with global 01..07 numbering.
    const sevenToc = c.toc({ cols: 3 }, makeTocEntries(7));
    const sevenCols = extractTocColumnStacks(sevenToc);
    expect(sevenCols.rowGap).toBe(18);
    expect(sevenCols.valign).toBe("start");
    expect(sevenCols.columns).toHaveLength(3);
    expect(sevenCols.columns.map(tocColumnEntryNumbers)).toStrictEqual([
      ["01", "02", "03"],
      ["04", "05"],
      ["06", "07"],
    ]);

    // Each column gets a distinct `headerRow` object reference (1.5pt primary bottom stroke)
    // and terminates its final row with a 1.2pt primary bottom rule (0.5pt borderLight interior).
    const h0 = sevenCols.columns[0]?.children[0]?.node;
    const h1 = sevenCols.columns[1]?.children[0]?.node;
    const h2 = sevenCols.columns[2]?.children[0]?.node;
    expect(h0).not.toBe(h1);
    expect(h1).not.toBe(h2);
    expect(h0).toStrictEqual(h1);
    for (const colStack of sevenCols.columns) {
      const hdr = colStack.children[0]?.node;
      expect(hdr?.type === "box" ? hdr.stroke?.bottom : undefined).toStrictEqual({
        weight: 1.5,
        color: "primary",
      });
      const entryBoxes = colStack.children.slice(1);
      for (let i = 0; i < entryBoxes.length; i += 1) {
        const entryNode = entryBoxes[i]?.node;
        const expectedRule =
          i === entryBoxes.length - 1
            ? { weight: 1.2, color: "primary" }
            : { weight: 0.5, color: "borderLight" };
        expect(entryNode?.type === "box" ? entryNode.stroke?.bottom : undefined).toStrictEqual(
          expectedRule,
        );
      }
    }

    // 3. `cols > entries.length` clamps to `entries.length` (no empty header-only column; safe for MAX_SAFE_INTEGER).
    const clampedTwo = extractTocColumnStacks(c.toc({ cols: 4, colGap: -0 }, makeTocEntries(2)));
    expect(Object.is(clampedTwo.rowGap, 0)).toBe(true);
    expect(clampedTwo.columns).toHaveLength(2);
    expect(clampedTwo.columns.map(tocColumnEntryNumbers)).toStrictEqual([["01"], ["02"]]);

    const hugeClamped = extractTocColumnStacks(
      c.toc({ cols: Number.MAX_SAFE_INTEGER }, makeTocEntries(2)),
    );
    expect(hugeClamped.columns).toHaveLength(2);

    const singleClamped = c.toc({ cols: 5 }, makeTocEntries(1));
    expect(singleClamped.type === "box" ? singleClamped.child?.type : undefined).toBe("stack");

    // 4. Prototype-inherited `cols`/`colGap` are ignored.
    const inheritedOpts: unknown = Object.create({ cols: 99, colGap: -5 });
    const inheritedToc: unknown = Reflect.apply(c.toc, undefined, [
      inheritedOpts,
      makeTocEntries(3),
    ]);
    expect(typeof inheritedToc === "object" && inheritedToc !== null).toBe(true);
    if (typeof inheritedToc === "object" && inheritedToc !== null) {
      const child: unknown = Reflect.get(inheritedToc, "child");
      expect(
        typeof child === "object" && child !== null ? Reflect.get(child, "type") : undefined,
      ).toBe("stack");
    }

    // 5. 12 entries with `cols: 2, colGap: 18` fit inside an 8x6 16:9 module with zero OVERFLOW
    // and clickable `#target` / `pageRef(target)` resolution.
    const twelveEntries = makeTocEntries(12);
    const twelveToc = c.toc(
      {
        cols: 2,
        colGap: 18,
        columns: { number: "SEC.", section: "SECTION", page: "PG" },
        label: "main-toc",
      },
      twelveEntries,
    );
    const twelveCols = extractTocColumnStacks(twelveToc);
    expect(twelveCols.columns.map(tocColumnEntryNumbers)).toStrictEqual([
      ["01", "02", "03", "04", "05", "06"],
      ["07", "08", "09", "10", "11", "12"],
    ]);

    const targetPages = twelveEntries.map((entry, idx) =>
      c.page(
        { id: entry.target, pageNumber: idx === 10 ? "A-1" : String(idx + 2) },
        c.p(entry.title),
      ),
    );
    const compiled = compile(
      c.document({
        pages: [
          c.page(
            { title: "Contents", lead: "Twelve sections balanced across two columns." },
            c.slideGrid([
              c.module({ span: "8x6" }, twelveToc),
              c.module({ span: "4x6" }, c.p("Sidebar")),
            ]),
          ),
          ...targetPages,
        ],
      }),
    );
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
      const md = compiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      expect(md).toContain("A-1");
      const pdf = compiled.emitPdf();
      expect(new TextDecoder().decode(pdf.subarray(0, 8))).toBe("%PDF-1.7");
    } finally {
      compiled.dispose();
    }
  });
});

describe("micro-atoms and exhibitFrame (Scenario 10)", () => {
  it("renders all bullets marker kinds safely in 16:9 and 4:5 without marker-gutter OVERFLOW", () => {
    const emptyList = c.bullets([]);
    expect(emptyList.type).toBe("list");
    if (emptyList.type === "list") {
      expect(emptyList.items).toStrictEqual([]);
    }

    const mixedItems: readonly Maybe<BulletItemInput>[] = [
      "Plain item at $42/sh",
      {
        lead: "Margin expansion:",
        body: "+$12M EBITDA gain in FY 2026E",
        children: [
          "Sub-item alpha",
          { lead: "Mix shift:", body: "Software reached 64% of revenue" },
        ],
      },
      { runs: ["Custom object item"], children: ["Nested child"] },
      false,
      null,
    ];

    const widePage = c.page(
      { title: "Bullets 16:9" },
      c.slideGrid([
        c.module({ span: "3x6", title: "Square" }, c.bullets(mixedItems, { marker: "square" })),
        c.module({ span: "3x6", title: "Disc" }, c.bullets(mixedItems, { marker: "disc" })),
        c.module({ span: "3x6", title: "Dash" }, c.bullets(mixedItems, { marker: "dash" })),
        c.module(
          { span: "3x6", title: "Number" },
          c.bullets(
            Array.from({ length: 10 }, (_, i) => `Step ${String(i + 1)}`),
            { marker: "number", start: 1, suffix: "." },
          ),
        ),
      ]),
    );
    const wideCompiled = compile(c.document({ pages: [widePage] }));
    try {
      expect(wideCompiled.diagnostics()).toStrictEqual([]);
    } finally {
      wideCompiled.dispose();
    }

    const portraitPages = (["square", "disc", "dash", "number"] as const).map((marker) =>
      c45.page(
        { title: `Marker ${marker}` },
        c45.slideGrid([
          c45.module(
            {},
            c45.bullets(
              marker === "number"
                ? [{ lead: "Tenth:", body: "Double-digit number gutter check." }]
                : mixedItems,
              {
                marker,
                ...(marker === "number" ? { start: 10 } : {}),
              },
            ),
          ),
        ]),
      ),
    );
    const portraitCompiled = compile(c45.document({ pages: portraitPages }));
    try {
      expect(portraitCompiled.diagnostics()).toStrictEqual([]);
    } finally {
      portraitCompiled.dispose();
    }

    // Empty and whitespace-only bodies in { lead, body } omit the trailing space separator.
    const leadOnly = c.bullets([
      { lead: "Empty:", body: "" },
      { lead: "Spaces:", body: "   " },
      { lead: "Array:", body: [] },
    ]);
    expect(leadOnly.type).toBe("list");
    if (leadOnly.type === "list") {
      expect(leadOnly.items).toStrictEqual([
        { runs: [strong("Empty:")] },
        { runs: [strong("Spaces:")] },
        { runs: [strong("Array:")] },
      ]);
    }

    // Inherited prototype `children` on bullet objects is ignored.
    const inheritedLead: unknown = Object.assign(Object.create({ children: ["polluted"] }), {
      lead: "Lead:",
      body: "Body",
    });
    const inheritedRuns: unknown = Object.assign(Object.create({ children: ["polluted"] }), {
      runs: "Plain",
    });
    const inheritedList: unknown = Reflect.apply(c.bullets, undefined, [
      [inheritedLead, inheritedRuns],
    ]);
    expect(inheritedList).toMatchObject({
      type: "list",
      items: [
        { runs: [strong("Lead:"), { type: "text", text: " " }, { type: "text", text: "Body" }] },
        { runs: [{ type: "text", text: "Plain" }] },
      ],
    });
    if (typeof inheritedList === "object" && inheritedList !== null) {
      const items: unknown = Reflect.get(inheritedList, "items");
      if (Array.isArray(items)) {
        for (let idx = 0; idx < items.length; idx += 1) {
          const entry: unknown = items[idx];
          expect(typeof entry === "object" && entry !== null).toBe(true);
          if (typeof entry === "object" && entry !== null) {
            expect(Object.hasOwn(entry, "children")).toBe(false);
          }
        }
      }
    }

    const nullMarker: unknown = Object.create(null);
    expectInvalidValue(() => c.bullets(["a"], { marker: "square", start: 2 }), "start");
    expectInvalidValue(() => c.bullets(["a"], { marker: "disc", suffix: ")" }), "suffix");
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [["a"], { marker: nullMarker }]),
      "marker",
    );
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[{ runs: "a", lead: "b", body: "c" }]]),
      "items[0]",
    );

    const sharedChild = { runs: "Shared" };
    expect(
      c.bullets([
        { runs: "A", children: [sharedChild] },
        { runs: "B", children: [sharedChild] },
      ]),
    ).toMatchObject({
      type: "list",
      items: [
        {
          runs: [{ type: "text", text: "A" }],
          children: [{ runs: [{ type: "text", text: "Shared" }] }],
        },
        {
          runs: [{ type: "text", text: "B" }],
          children: [{ runs: [{ type: "text", text: "Shared" }] }],
        },
      ],
    });
    const cyclicRunsItem: { runs: string; children: unknown[] } = { runs: "a", children: [] };
    cyclicRunsItem.children.push(cyclicRunsItem);
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[cyclicRunsItem]]),
      "items[0].children[0]",
    );
    const cyclicLeadItem: { lead: string; body: string; children: unknown[] } = {
      lead: "Lead:",
      body: "Body",
      children: [],
    };
    cyclicLeadItem.children.push(cyclicLeadItem);
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[cyclicLeadItem]]),
      "items[0].children[0]",
    );

    // Tagged non-inline objects (with own `type`) must fail fast instead of falling through to `{ runs }`.
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[text("body", "hello")]]),
      "items[0].runs[0]",
    );
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[c.p("hello")]]),
      "items[0].runs[0]",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.bullets, undefined, [[{ type: "text", text: "hybrid", runs: ["oops"] }]]),
      "items[0].runs[0]",
    );
    expectInvalidValue(
      () => Reflect.apply(c.bullets, undefined, [[c.disclaimer("x")]]),
      "items[0].runs[0].type",
    );

    // Inherited prototype `type` is ignored so plain `{ runs }` still succeeds.
    const inheritedTypeBullet: unknown = Object.assign(Object.create({ type: "disclaimer" }), {
      runs: "Inherited type ignored",
    });
    expect(Reflect.apply(c.bullets, undefined, [[inheritedTypeBullet]])).toMatchObject({
      type: "list",
      items: [{ runs: [{ type: "text", text: "Inherited type ignored" }] }],
    });
  });

  it("renders kpi with semantic deltaTone and nodeLabel, takeaway with tones, and p with financial rules", () => {
    const para = c.p("EPS +$3/sh in FY 2026E", { align: "end", color: "primary", label: "p-eps" });
    expect(para.type).toBe("text");
    if (para.type === "text") {
      expect(para.textStyle).toBe("body");
      expect(para.align).toBe("end");
      expect(para.color).toBe("primary");
      expect(para.label).toBe("p-eps");
      expect(para.runs).toStrictEqual([
        { type: "text", text: "EPS +\u2060$3\u2060/\u2060sh in FY\u00A02026E" },
      ]);
    }

    const metric = c.kpi({
      label: "Free cash flow",
      value: "$4.2B",
      delta: "+18.4%",
      deltaTone: "positive",
      note: "FY 2026E consensus",
      nodeLabel: "kpi-fcf",
    });
    expect(metric.type).toBe("stack");
    if (metric.type === "stack") {
      expect(metric.label).toBe("kpi-fcf");
      expect(metric.children).toHaveLength(3);
      expect(expectText(metric.children[1]?.node).runs).toStrictEqual([
        { type: "text", text: "$4.2B" },
        { type: "text", text: "\u00A0" },
        {
          type: "span",
          style: { textStyle: "kpiDelta", color: "positive" },
          runs: [{ type: "text", text: "+18.4%" }],
        },
      ]);
    }

    const calloutBox = c.takeaway("Core takeaway at $42/sh.", {
      tone: "warning",
      label: "tk-warn",
    });
    expect(calloutBox.type).toBe("box");
    if (calloutBox.type === "box") {
      expect(calloutBox.label).toBe("tk-warn");
      expect(calloutBox.fill).toStrictEqual({ type: "solid", color: "surface" });
      expect(calloutBox.stroke).toStrictEqual({ left: { weight: 2.5, color: "warning" } });
    }

    expectInvalidValue(
      () => Reflect.apply(c.takeaway, undefined, ["Bad tone", { tone: "muted" }]),
      "tone",
    );
    expectInvalidValue(() => c.takeaway("   "), "runs");
    expectInvalidValue(() => c.kpi({ label: " ", value: "1" }), "label");
    expectInvalidValue(
      () => Reflect.apply(c.kpi, undefined, [{ label: "Rev", value: "$1B", deltaTone: "blue" }]),
      "deltaTone",
    );

    // Inherited prototype options are ignored across atoms, hero, and toc.
    const inheritedKpiOpts: unknown = Object.assign(Object.create({ nodeLabel: "polluted" }), {
      label: "Rev",
      value: "$1B",
    });
    const inheritedAtomOpt: unknown = Object.create({
      label: "polluted",
      align: "end",
      color: "primary",
      tone: "warning",
      marker: "disc",
    });
    const inheritedExhibitOpts: unknown = Object.assign(
      Object.create({ label: "polluted", tag: "polluted" }),
      {
        body: c.p("Body"),
      },
    );
    const inheritedHeroOpts: unknown = Object.assign(Object.create({ label: "polluted" }), {
      title: "Hero",
    });
    const kpiFromInherited: unknown = Reflect.apply(c.kpi, undefined, [inheritedKpiOpts]);
    const pFromInherited: unknown = Reflect.apply(c.p, undefined, ["Text", inheritedAtomOpt]);
    const bulletsFromInherited: unknown = Reflect.apply(c.bullets, undefined, [
      ["Item"],
      inheritedAtomOpt,
    ]);
    const takeawayFromInherited: unknown = Reflect.apply(c.takeaway, undefined, [
      "Note",
      inheritedAtomOpt,
    ]);
    const exhibitFromInherited: unknown = Reflect.apply(c.exhibitFrame, undefined, [
      inheritedExhibitOpts,
    ]);
    const heroFromInherited: unknown = Reflect.apply(c.hero, undefined, [inheritedHeroOpts]);
    const tocFromInherited: unknown = Reflect.apply(c.toc, undefined, [
      inheritedAtomOpt,
      [{ title: "Sec", target: "p1" }],
    ]);
    for (const node of [
      kpiFromInherited,
      pFromInherited,
      bulletsFromInherited,
      takeawayFromInherited,
      exhibitFromInherited,
      heroFromInherited,
      tocFromInherited,
    ]) {
      expect(typeof node === "object" && node !== null).toBe(true);
      if (typeof node === "object" && node !== null) {
        expect(Reflect.get(node, "label")).toBeUndefined();
      }
    }
    expect(pFromInherited).not.toHaveProperty("align");
    expect(pFromInherited).not.toHaveProperty("color");
    expect(bulletsFromInherited).toMatchObject({ marker: { type: "square" } });
    expect(takeawayFromInherited).toMatchObject({
      stroke: { left: { weight: 2.5, color: "primary" } },
    });
    expect(JSON.stringify(exhibitFromInherited)).not.toContain("POLLUTED");
  });

  it("prevents silent inline wrap with NBSP (emitting OVERFLOW) and supports deltaLayout: below with extendTheme (Scenario 10)", () => {
    const revInline = c45.kpi({
      label: "FY 2028E Rev",
      value: "$892M",
      delta: "+11%",
      deltaTone: "positive",
      nodeLabel: "kpi-rev-inline",
    });
    const marginInline = c45.kpi({
      label: "EBITDA Margin",
      value: "30.6%",
      delta: "+420 bps",
      deltaTone: "positive",
      nodeLabel: "kpi-margin-inline",
    });

    // Inline span references theme `kpiDelta` via SpanStyleSpec.textStyle and maps spaces to NBSP.
    if (marginInline.type === "stack") {
      expect(expectText(marginInline.children[1]?.node).runs).toStrictEqual([
        { type: "text", text: "30.6%" },
        { type: "text", text: "\u00A0" },
        {
          type: "span",
          style: { textStyle: "kpiDelta", color: "positive" },
          runs: [{ type: "text", text: "+420\u00A0bps" }],
        },
      ]);
    }

    const inlineCompiled = compile(
      c45.document({
        pages: [
          c45.page(
            {},
            stack({ gap: 12 }, [box({ width: 140 }, revInline), box({ width: 140 }, marginInline)]),
          ),
        ],
      }),
    );
    try {
      const overflowDiags = inlineCompiled.diagnostics().filter((d) => d.code === "OVERFLOW");
      expect(overflowDiags).toHaveLength(2);
      for (const diag of overflowDiags) {
        expect(diag.message).toContain("horizontal overflow");
      }
      const md = inlineCompiled.toMarkdown("layout", { wrappers: "expanded" });
      expect(md).toContain("140x36pt] | kpiValue | 1L");
      expect(md).not.toContain("| kpiValue | 2L");
      expect(md).not.toContain("x72pt] | kpiValue");
    } finally {
      inlineCompiled.dispose();
    }

    // Inline NBSP preserves newline, link.href, and pageRef.targetId untouched.
    const richInline = c45.kpi({
      label: "Linked Metric",
      value: "$100M",
      delta: [link("https://example.com/a b", "+5 bps\nYoY"), " ", pageRef("sec 1")],
      deltaTone: "accent",
    });
    expect(richInline.type).toBe("stack");
    if (richInline.type === "stack") {
      const valNode = expectText(richInline.children[1]?.node);
      expect(valNode.runs[2]).toStrictEqual({
        type: "span",
        style: { textStyle: "kpiDelta", color: "accent" },
        runs: [
          {
            type: "link",
            href: "https://example.com/a b",
            runs: [{ type: "text", text: "+5\u00A0bps\nYoY" }],
          },
          { type: "text", text: "\u00A0" },
          { type: "pageRef", targetId: "sec 1" },
        ],
      });
    }

    // deltaLayout: "below" emits separate text("kpiDelta", ...) between kpiValue and kpiNote with zero diagnostics.
    const revBelow = c45.kpi({
      label: "FY 2028E Rev",
      value: "$892M",
      delta: "+11%",
      deltaTone: "positive",
      deltaLayout: "below",
      note: "Consensus estimate",
      align: "center",
    });
    const marginBelow = c45.kpi({
      label: "EBITDA Margin",
      value: "30.6%",
      delta: "+420 bps",
      deltaTone: "positive",
      deltaLayout: "below",
      note: "vs FY 2025",
    });
    expect(revBelow.type).toBe("stack");
    if (revBelow.type === "stack") {
      expect(revBelow.children).toHaveLength(4);
      expect(expectText(revBelow.children[0]?.node).textStyle).toBe("kpiLabel");
      expect(expectText(revBelow.children[1]?.node).textStyle).toBe("kpiValue");
      const deltaNode = expectText(revBelow.children[2]?.node);
      expect(deltaNode.textStyle).toBe("kpiDelta");
      expect(deltaNode.color).toBe("positive");
      expect(deltaNode.align).toBe("center");
      expect(expectText(revBelow.children[3]?.node).textStyle).toBe("kpiNote");
    }

    // Omitted deltaTone leaves color unset on both inline and below layouts so extendTheme
    // kpiDelta.color applies uniformly (canonical themes default kpiDelta.color to "muted").
    const defaultToneInline = c45.kpi({ label: "Margin", value: "30.6%", delta: "+420 bps" });
    if (defaultToneInline.type === "stack") {
      expect(expectText(defaultToneInline.children[1]?.node).runs[2]).toStrictEqual({
        type: "span",
        style: { textStyle: "kpiDelta" },
        runs: [{ type: "text", text: "+420\u00A0bps" }],
      });
    }
    const defaultToneBelow = c45.kpi({
      label: "Margin",
      value: "30.6%",
      delta: "+420 bps",
      deltaLayout: "below",
    });
    if (defaultToneBelow.type === "stack") {
      expect(expectText(defaultToneBelow.children[2]?.node).color).toBeUndefined();
      // Spaces stay regular ASCII spaces in "below" mode so long deltas wrap at tight leading.
      expect(expectText(defaultToneBelow.children[2]?.node).runs).toStrictEqual([
        { type: "text", text: "+420 bps" },
      ]);
    }

    const customTheme = extendTheme(c45.themes.light, {
      textStyles: { kpiDelta: { size: 15, leading: 22, color: "secondary" } },
    });
    const belowCompiled = compile(
      c45.document({
        themes: { light: customTheme },
        pages: [
          c45.page(
            {},
            stack({ gap: 12 }, [
              box({ width: 140 }, revBelow),
              box({ width: 140 }, marginBelow),
              box({ width: 140 }, defaultToneBelow),
            ]),
          ),
        ],
      }),
    );
    try {
      expect(belowCompiled.diagnostics()).toStrictEqual([]);
      const md = belowCompiled.toMarkdown("layout", { wrappers: "expanded" });
      expect(md).toContain("x22pt] | kpiDelta | 1L");
    } finally {
      belowCompiled.dispose();
    }

    // Inline layout tracks overridden kpiDelta typography, color, and scoped box themes
    // while keeping paragraph leading anchored to kpiValue (36pt).
    const baseInlineFit = compile(
      c45.document({
        pages: [c45.page({}, box({ width: 170 }, defaultToneInline))],
      }),
    );
    const oversizedDeltaTheme = extendTheme(c45.themes.light, {
      textStyles: { kpiDelta: { size: 22, leading: 60, color: "secondary" } },
    });
    const recoloredDeltaTheme = extendTheme(c45.themes.light, {
      textStyles: { kpiDelta: { color: "accent" } },
    });
    const oversizedInline = compile(
      c45.document({
        themes: { bigDelta: oversizedDeltaTheme },
        pages: [c45.page({}, box({ width: 170, theme: "bigDelta" }, defaultToneInline))],
      }),
    );
    const recoloredInline = compile(
      c45.document({
        themes: { light: recoloredDeltaTheme },
        pages: [c45.page({}, box({ width: 170 }, defaultToneInline))],
      }),
    );
    try {
      expect(baseInlineFit.diagnostics()).toStrictEqual([]);
      const oversizedDiags = oversizedInline.diagnostics().filter((d) => d.code === "OVERFLOW");
      expect(oversizedDiags).toHaveLength(1);
      expect(oversizedDiags[0]?.message).toContain("horizontal overflow");
      expect(oversizedInline.toMarkdown("layout", { wrappers: "expanded" })).toContain(
        "170x36pt] | kpiValue | 1L",
      );
      expect(recoloredInline.diagnostics()).toStrictEqual([]);
      expect(Buffer.compare(baseInlineFit.emitPdf(), recoloredInline.emitPdf())).not.toBe(0);
    } finally {
      baseInlineFit.dispose();
      oversizedInline.dispose();
      recoloredInline.dispose();
    }

    // Valid deltaLayout allowed when delta is omitted (data-driven mapping ergonomics).
    const noDeltaBelow = c45.kpi({ label: "Net Debt", value: "$120M", deltaLayout: "below" });
    expect(noDeltaBelow.type).toBe("stack");
    if (noDeltaBelow.type === "stack") {
      expect(noDeltaBelow.children).toHaveLength(2);
    }

    // Invalid deltaLayout rejected eagerly (even when delta is omitted or null-prototype).
    expectInvalidValue(
      () =>
        Reflect.apply(c45.kpi, undefined, [{ label: "Rev", value: "$1B", deltaLayout: "side" }]),
      "deltaLayout",
    );
    const nullLayout: unknown = Object.create(null);
    expectInvalidValue(
      () =>
        Reflect.apply(c45.kpi, undefined, [
          { label: "Rev", value: "$1B", delta: "+1%", deltaLayout: nullLayout },
        ]),
      "deltaLayout",
    );
  });

  it("bounds timelineBars and multiScenarioLines inside exhibitFrame with zero UNBOUNDED_SIZE", () => {
    const barsExhibit = c.exhibitFrame({
      tag: "exhibit 1",
      title: "Annual revenue ($M)",
      subtitle: "FY 2023 - FY 2027E",
      body: chart(
        timelineBars({
          categories: ["FY23", "FY24", "FY25", "FY26E", "FY27E"],
          values: [410, 485, 560, 645, 740],
          forecastStart: 3,
          valueFmt: "${:,.0f}",
          showValues: true,
          marks: [referenceLine(600, { label: "Target" })],
        }),
      ),
      source: "Source: Company filings and estimates.",
    });

    const linesExhibit = c.exhibitFrame({
      tag: "exhibit 2",
      title: "Scenario trajectories",
      body: chart(
        multiScenarioLines({
          categories: ["2024", "2025", "2026E", "2027E"],
          series: [
            lineSeries("Upside", [100, 125, 158, 195]),
            lineSeries("Base", [100, 118, 138, 160]),
            lineSeries("Downside", [100, 108, 115, 122]),
          ],
          forecastStart: 2,
          valueFmt: "{:,.0f}",
          endLabels: "nameAndValue",
          marks: [callout({ categoryIndex: 3, value: 195, text: "Peak" })],
        }),
      ),
      fill: "cardFill",
      stroke: { weight: 0.5, color: "borderLight" },
      padding: 10,
      source: "Source: Internal scenarios.",
      label: "framed-lines",
    });

    const compiled = compile(
      c.document({
        pages: [
          c.page(
            { title: "Exhibits" },
            c.slideGrid([
              c.module({ span: "6x6" }, [flex(1, barsExhibit)]),
              c.module({ span: "6x6" }, [flex(1, linesExhibit)]),
            ]),
          ),
        ],
      }),
    );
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
            { title: "Portrait exhibit" },
            c45.slideGrid([
              c45.module({ span: "12x4" }, [
                flex(
                  1,
                  c45.exhibitFrame({
                    title: "Revenue",
                    body: chart(
                      timelineBars({
                        categories: ["24", "25", "26E"],
                        values: [100, 130, 165],
                        forecastStart: 2,
                        valueFmt: "${:,.0f}",
                      }),
                    ),
                    source: "Source: Filings",
                  }),
                ),
              ]),
              c45.module(
                { span: "12x2" },
                c45.takeaway("Portrait takeaway callout in FY 2026E.", {
                  tone: "positive",
                }),
              ),
            ]),
          ),
          c45.page(
            { title: "Portrait scenarios" },
            c45.slideGrid([
              c45.module({}, [
                flex(
                  1,
                  c45.exhibitFrame({
                    tag: "exhibit 3",
                    title: "Scenario trajectories",
                    body: chart(
                      multiScenarioLines({
                        categories: ["24", "25", "26E", "27E"],
                        series: [
                          lineSeries("Bull", [100, 128, 162, 200]),
                          lineSeries("Base", [100, 118, 138, 160]),
                        ],
                        forecastStart: 2,
                        valueFmt: "{:,.0f}",
                        endLabels: "nameAndValue",
                      }),
                    ),
                    source: "Source: Estimates",
                  }),
                ),
              ]),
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

  it('defaults themed exhibitFrame fill to "canvas", honors explicit overrides, and leaves plain/core exhibits transparent (Scenario 9)', () => {
    const themed = c.exhibitFrame({ theme: "dark", title: "T", body: c.p("Dark") });
    expect(themed.type).toBe("box");
    if (themed.type === "box") {
      expect(themed.theme).toBe("dark");
      expect(themed.fill).toStrictEqual({ type: "solid", color: "canvas" });
      expect(themed.align).toBe("stretch");
      expect(themed.valign).toBe("stretch");
    }

    const solidOverride = c.exhibitFrame({
      theme: "dark",
      fill: "surface",
      title: "T",
      body: c.p("Solid"),
    });
    expect(solidOverride.type).toBe("box");
    if (solidOverride.type === "box") {
      expect(solidOverride.theme).toBe("dark");
      expect(solidOverride.fill).toStrictEqual({ type: "solid", color: "surface" });
    }

    const grad = linearGradient({
      start: { x: 0, y: 0 },
      end: { x: 1, y: 0 },
      stops: [
        { offset: 0, color: "canvas" },
        { offset: 1, color: "surface" },
      ],
    });
    const gradOverride = c.exhibitFrame({
      theme: "dark",
      fill: grad,
      title: "T",
      body: c.p("Grad"),
    });
    expect(gradOverride.type).toBe("box");
    if (gradOverride.type === "box") {
      expect(gradOverride.theme).toBe("dark");
      expect(gradOverride.fill).toStrictEqual(grad);
    }

    // Unthemed exhibitFrame leaves `fill` undefined (both unwrapped and padded wrapper).
    const plain = c.exhibitFrame({ title: "T", body: c.p("Plain") });
    expect(plain.type).toBe("stack");
    const paddedPlain = c.exhibitFrame({ title: "T", padding: 8, body: c.p("Padded") });
    expect(paddedPlain.type).toBe("box");
    if (paddedPlain.type === "box") {
      expect(paddedPlain.theme).toBeUndefined();
      expect(paddedPlain.fill).toBeUndefined();
    }

    // Raw core `exhibit({ theme, body })` stays transparent (fill omitted).
    const rawCoreExhibit = exhibit({ theme: "dark", body: c.p("Raw") });
    expect(rawCoreExhibit.type).toBe("box");
    if (rawCoreExhibit.type === "box") {
      expect(rawCoreExhibit.theme).toBe("dark");
      expect(rawCoreExhibit.fill).toBeUndefined();
    }

    // Runtime `fill: null` forwards to core `exhibit()`/`box()` and fails with INVALID_VALUE.
    expectInvalidValue(
      () => Reflect.apply(c.exhibitFrame, undefined, [{ fill: null, title: "T", body: c.p("X") }]),
      "fill",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.exhibitFrame, undefined, [
          { theme: "dark", fill: null, title: "T", body: c.p("X") },
        ]),
      "fill",
    );
  });
});
