import { describe, expect, it } from "vitest";

import {
  callout,
  chart,
  flex,
  isF10Error,
  lineSeries,
  link,
  multiScenarioLines,
  referenceLine,
  strong,
  timelineBars,
} from "f10";
import type { ErrorCode, Maybe, NodeSpec } from "f10";
import { compile } from "f10/node";

import type { BulletItemInput } from "../src/index.js";
import {
  bullets,
  consultingDocument,
  consultingPage,
  exhibitFrame,
  hero,
  kpi,
  module,
  p,
  slideGrid,
  takeaway,
  toc,
} from "../src/index.js";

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

describe("hero and clickable toc bodies (Scenario 8)", () => {
  it("uses 0.85/1.15 optical springs, row meta on 16:9, stack meta on 4:5, and compiles all variants", () => {
    const cover16x9 = hero({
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

    const cover4x5 = hero({
      format: "4:5",
      eyebrow: "briefing",
      title: "Portrait Cover",
      meta: [
        { label: "ticker", value: "ACME" },
        { label: "target", value: "$145/sh" },
      ],
    });
    expect(collectNodeTypes(cover4x5)).not.toContain("row");

    const divider = hero({
      numeral: "01",
      title: "Executive Summary",
      titleScale: "section",
      valign: "top",
    });
    expect(divider.type).toBe("box");

    const closing = hero({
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
      consultingDocument({
        pages: [
          consultingPage({}, cover16x9),
          consultingPage({ id: "sec-1", theme: "dark" }, divider),
          consultingPage({ id: "close" }, closing),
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
      consultingDocument({
        format: "4:5",
        pages: [consultingPage({ format: "4:5" }, cover4x5)],
      }),
    );
    try {
      expect(compiledPortrait.diagnostics()).toStrictEqual([]);
    } finally {
      compiledPortrait.dispose();
    }
  });

  it("generates clickable #target internal links and pageRef numbers in toc", () => {
    const tocBody = toc(
      {
        title: "Contents",
        lead: "Navigate directly to each section.",
        columns: { number: "sec", section: "topic", page: "pg" },
      },
      [
        { title: "Executive summary", target: "sec-exec" },
        { number: "A1", title: ["Appendix ", strong("FY 2026E")], target: "sec-app" },
        false,
        null,
      ],
    );
    const json = JSON.stringify(tocBody);
    expect(json).toContain('"#sec-exec"');
    expect(json).toContain('"targetId":"sec-exec"');
    expect(json).toContain('"#sec-app"');
    expect(json).toContain('"targetId":"sec-app"');
    expect(json).toContain('"01"');
    expect(json).toContain('"A1"');

    const unheadedToc = toc([{ title: "Only section", target: "sec-exec" }]);
    const autoToc = toc({ title: "Auto contents", titleBand: "auto" }, [
      { title: "Only section", target: "sec-exec" },
    ]);

    const compiled = compile(
      consultingDocument({
        pages: [
          consultingPage({}, tocBody),
          consultingPage({}, unheadedToc),
          consultingPage({}, autoToc),
          consultingPage({ id: "sec-exec" }, slideGrid([module({}, p("Exec"))])),
          consultingPage({ id: "sec-app", pageNumber: "A-1" }, slideGrid([module({}, p("App"))])),
        ],
      }),
    );
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      expect(compiled.summary().canEmitPdf).toBe(true);
      const mdFixed = compiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const mdAuto = compiled.toMarkdown("layout", { pages: [3], wrappers: "expanded" });
      expect(mdFixed).toContain("900x85.5pt");
      expect(mdAuto).toContain("900x32.5pt");
      expect(mdFixed).toContain("A-1");
      const pdf = compiled.emitPdf();
      expect(new TextDecoder().decode(pdf.subarray(0, 8))).toBe("%PDF-1.7");
    } finally {
      compiled.dispose();
    }

    const portraitTocCompiled = compile(
      consultingDocument({
        format: "4:5",
        pages: [
          consultingPage(
            { format: "4:5" },
            toc({ format: "4:5", title: "Contents" }, [
              { title: "Overview", target: "p-ov" },
              { title: "Appendix", target: "p-app" },
            ]),
          ),
          consultingPage(
            { format: "4:5", id: "p-ov" },
            slideGrid({ format: "4:5" }, [module({}, p("Overview"))]),
          ),
          consultingPage(
            { format: "4:5", id: "p-app", pageNumber: "A-1" },
            slideGrid({ format: "4:5" }, [module({}, p("Appendix"))]),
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
      expect(mdPortraitToc).toContain("A-1");
    } finally {
      portraitTocCompiled.dispose();
    }
  });

  it("fails fast with structured F10Error on invalid hero and toc inputs", () => {
    expectInvalidValue(() => hero({}), "hero");
    expectInvalidValue(() => hero({ rule: "accent" }), "hero");
    expectInvalidValue(() => hero({ title: "Ok", meta: [] }), "meta");
    expectInvalidValue(
      () =>
        hero({
          title: "Ok",
          meta: [
            { label: "1", value: "a" },
            { label: "2", value: "b" },
            { label: "3", value: "c" },
            { label: "4", value: "d" },
            { label: "5", value: "e" },
          ],
        }),
      "meta",
    );
    expectInvalidValue(() => hero({ byline: {} }), "byline");
    expectInvalidValue(
      () => hero({ byline: { author: [], date: "December 2026" } }),
      "byline.author",
    );
    expectInvalidValue(() => hero({ eyebrow: "  " }), "eyebrow");
    expectInvalidValue(
      () => Reflect.apply(hero, undefined, [{ title: "Ok", valign: "bottom" }]),
      "valign",
    );
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(hero, undefined, [{ title: "Ok", align: nullProto }]),
      "align",
    );

    expectInvalidValue(() => toc([]), "entries");
    expectInvalidValue(() => toc([null, false]), "entries");
    expectInvalidValue(() => toc({ lead: "No title" }, [{ title: "Sec", target: "p1" }]), "lead");
    expectInvalidValue(
      () => toc([{ title: link("https://example.com", "Nested"), target: "p1" }]),
      "entries[0].title[0]",
    );
    expectInvalidValue(
      () => toc([{ title: strong(link("https://example.com", "Deep")), target: "p1" }]),
      "entries[0].title[0].runs[0]",
    );
    expectInvalidValue(() => toc([{ title: "Sec", target: "#p1" }]), "entries[0].target");
    expectInvalidValue(() => toc([{ title: "Sec", target: "has space" }]), "entries[0].target");
    expectInvalidValue(() => toc([{ title: "Sec", target: "" }]), "entries[0].target");
    expectF10Error(
      () => toc([{ title: "Sec", target: "bad\nid" }]),
      "CONTROL_CHARACTER",
      "entries[0].target",
    );
    expectF10Error(
      () => toc([{ title: "Sec", target: "bad\u007fid" }]),
      "CONTROL_CHARACTER",
      "entries[0].target",
    );
  });
});

describe("micro-atoms and exhibitFrame (Scenario 9)", () => {
  it("renders all bullets marker kinds safely in 16:9 and 4:5 without marker-gutter OVERFLOW", () => {
    const emptyList = bullets([]);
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

    const widePage = consultingPage(
      {},
      slideGrid({ title: "Bullets 16:9" }, [
        module({ span: "3x6", title: "Square" }, bullets(mixedItems, { marker: "square" })),
        module({ span: "3x6", title: "Disc" }, bullets(mixedItems, { marker: "disc" })),
        module({ span: "3x6", title: "Dash" }, bullets(mixedItems, { marker: "dash" })),
        module(
          { span: "3x6", title: "Number" },
          bullets(
            Array.from({ length: 10 }, (_, i) => `Step ${String(i + 1)}`),
            { marker: "number", start: 1, suffix: "." },
          ),
        ),
      ]),
    );
    const wideCompiled = compile(consultingDocument({ pages: [widePage] }));
    try {
      expect(wideCompiled.diagnostics()).toStrictEqual([]);
    } finally {
      wideCompiled.dispose();
    }

    const portraitPages = (["square", "disc", "dash", "number"] as const).map((marker) =>
      consultingPage(
        { format: "4:5" },
        slideGrid({ format: "4:5", title: `Marker ${marker}` }, [
          module(
            {},
            bullets(
              marker === "number"
                ? [{ lead: "Tenth:", body: "Double-digit number gutter check." }]
                : mixedItems,
              {
                format: "4:5",
                marker,
                ...(marker === "number" ? { start: 10 } : {}),
              },
            ),
          ),
        ]),
      ),
    );
    const portraitCompiled = compile(consultingDocument({ format: "4:5", pages: portraitPages }));
    try {
      expect(portraitCompiled.diagnostics()).toStrictEqual([]);
    } finally {
      portraitCompiled.dispose();
    }

    // Empty and whitespace-only bodies in { lead, body } omit the trailing space separator.
    const leadOnly = bullets([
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
    const inheritedList: unknown = Reflect.apply(bullets, undefined, [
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
    expectInvalidValue(() => bullets(["a"], { marker: "square", start: 2 }), "start");
    expectInvalidValue(() => bullets(["a"], { marker: "disc", suffix: ")" }), "suffix");
    expectInvalidValue(
      () => Reflect.apply(bullets, undefined, [["a"], { marker: nullMarker }]),
      "marker",
    );
    expectInvalidValue(
      () => Reflect.apply(bullets, undefined, [[{ runs: "a", lead: "b", body: "c" }]]),
      "items[0]",
    );

    const sharedChild = { runs: "Shared" };
    expect(
      bullets([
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
      () => Reflect.apply(bullets, undefined, [[cyclicRunsItem]]),
      "items[0].children[0]",
    );
    const cyclicLeadItem: { lead: string; body: string; children: unknown[] } = {
      lead: "Lead:",
      body: "Body",
      children: [],
    };
    cyclicLeadItem.children.push(cyclicLeadItem);
    expectInvalidValue(
      () => Reflect.apply(bullets, undefined, [[cyclicLeadItem]]),
      "items[0].children[0]",
    );
  });

  it("renders kpi with semantic deltaTone and nodeLabel, takeaway with tones, and p with financial rules", () => {
    const para = p("EPS +$3/sh in FY 2026E", { align: "end", color: "primary", label: "p-eps" });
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

    const metric = kpi({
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
      expect(JSON.stringify(metric.children[1]?.node)).toContain('"color":"positive"');
    }

    const calloutBox = takeaway("Core takeaway at $42/sh.", {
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
      () => Reflect.apply(takeaway, undefined, ["Bad tone", { tone: "muted" }]),
      "tone",
    );
    expectInvalidValue(() => takeaway("   "), "runs");
    expectInvalidValue(() => kpi({ label: " ", value: "1" }), "label");
    expectInvalidValue(
      () => Reflect.apply(kpi, undefined, [{ label: "Rev", value: "$1B", deltaTone: "blue" }]),
      "deltaTone",
    );
  });

  it("bounds timelineBars and multiScenarioLines inside exhibitFrame with zero UNBOUNDED_SIZE", () => {
    const barsExhibit = exhibitFrame({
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

    const linesExhibit = exhibitFrame({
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
      consultingDocument({
        pages: [
          consultingPage(
            {},
            slideGrid({ title: "Exhibits" }, [
              module({ span: "6x6" }, [flex(1, barsExhibit)]),
              module({ span: "6x6" }, [flex(1, linesExhibit)]),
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
      consultingDocument({
        format: "4:5",
        pages: [
          consultingPage(
            { format: "4:5" },
            slideGrid({ format: "4:5", title: "Portrait exhibit" }, [
              module({ span: "12x4" }, [
                flex(
                  1,
                  exhibitFrame({
                    format: "4:5",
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
              module(
                { span: "12x2" },
                takeaway("Portrait takeaway callout in FY 2026E.", {
                  format: "4:5",
                  tone: "positive",
                }),
              ),
            ]),
          ),
          consultingPage(
            { format: "4:5" },
            slideGrid({ format: "4:5", title: "Portrait scenarios" }, [
              module({}, [
                flex(
                  1,
                  exhibitFrame({
                    format: "4:5",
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
});
