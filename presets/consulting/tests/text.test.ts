import { describe, expect, it } from "vitest";

import { emph, isF10Error, link, pageNumber, pageRef, span, strong, sup, totalPages } from "f10";

import { applyFinancialInlines, applyFinancialTextRules, upper } from "../src/index.js";

const WJ = "\u2060";
const NBSP = "\u00A0";

function expectInvalidValue(fn: () => unknown, astPath?: string): void {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(isF10Error(caught)).toBe(true);
  if (isF10Error(caught)) {
    expect(caught.code).toBe("INVALID_VALUE");
    if (astPath !== undefined) {
      expect(caught.astPath).toBe(astPath);
    }
  }
}

describe("financial text rules and deterministic uppercasing (Scenario 3)", () => {
  it("inserts word joiners for per-share units without touching unrelated words", () => {
    expect(applyFinancialTextRules("$42/sh")).toBe(`$42${WJ}/${WJ}sh`);
    expect(applyFinancialTextRules("($/sh)")).toBe(`($${WJ}/${WJ}sh)`);
    expect(applyFinancialTextRules("5/sh")).toBe(`5${WJ}/${WJ}sh`);
    expect(applyFinancialTextRules("/sh")).toBe(`${WJ}/${WJ}sh`);
    expect(applyFinancialTextRules("($42.50/sh)")).toBe(`($42.50${WJ}/${WJ}sh)`);
    expect(applyFinancialTextRules("EPS in $/sh terms")).toBe(`EPS in $${WJ}/${WJ}sh terms`);
    expect(applyFinancialTextRules("bash/sh")).toBe("bash/sh");
    expect(applyFinancialTextRules("5/share")).toBe("5/share");
  });

  it("inserts word joiners between +/- sign and currency digits", () => {
    expect(applyFinancialTextRules("+$12M")).toBe(`+${WJ}$12M`);
    expect(applyFinancialTextRules("-$3.4B")).toBe(`-${WJ}$3.4B`);
    expect(applyFinancialTextRules("+$0")).toBe(`+${WJ}$0`);
    expect(applyFinancialTextRules("+$")).toBe("+$");
    expect(applyFinancialTextRules("range +$4M to -$2M")).toBe(`range +${WJ}$4M to -${WJ}$2M`);
  });

  it("inserts non-breaking spaces in fiscal and calendar period tags", () => {
    expect(applyFinancialTextRules("FY 2026E")).toBe(`FY${NBSP}2026E`);
    expect(applyFinancialTextRules("CY 2025")).toBe(`CY${NBSP}2025`);
    expect(applyFinancialTextRules("Q4 2026")).toBe(`Q4${NBSP}2026`);
    expect(applyFinancialTextRules("Q1 1999A")).toBe(`Q1${NBSP}1999A`);
    expect(applyFinancialTextRules("Q5 2026")).toBe("Q5 2026");
    expect(applyFinancialTextRules("FY 2026EE")).toBe("FY 2026EE");
    expect(applyFinancialTextRules("XFY 2026")).toBe("XFY 2026");
  });

  it("is strictly idempotent across combined and pre-joined inputs", () => {
    const samples = [
      "",
      "Plain prose without financial tokens.",
      "+$42/sh in FY 2026E vs -$3.4B in CY 2025 (Q4 2026).",
      `($${WJ}/sh) and ($/${WJ}sh) and +${WJ}$12M`,
      "/sh",
      `FY${NBSP}2026E Q1 2027P`,
      "5/sh 10/sh 5/share bash/sh",
    ];
    for (const sample of samples) {
      const once = applyFinancialTextRules(sample);
      const twice = applyFinancialTextRules(once);
      expect(twice).toBe(once);
    }
  });

  it("transforms inline text runs only while leaving link.href and pageRef.targetId untouched", () => {
    const href = "https://example.com/+$10/sh?p=FY 2026E";
    const runs = applyFinancialInlines([
      "Target ",
      false,
      null,
      undefined,
      strong("+$12/sh"),
      " ",
      emph(["in ", sup("FY 2026E")]),
      " ",
      span({ color: "positive", tnum: true }, "-$3.4B"),
      " ",
      link(href, "See $42/sh memo"),
      " p.",
      pageNumber(),
      "/",
      totalPages(),
      " ref ",
      pageRef("sec-FY-2026E"),
    ]);

    expect(runs).toStrictEqual([
      { type: "text", text: "Target " },
      { type: "strong", runs: [{ type: "text", text: `+${WJ}$12${WJ}/${WJ}sh` }] },
      { type: "text", text: " " },
      {
        type: "emph",
        runs: [
          { type: "text", text: "in " },
          { type: "sup", runs: [{ type: "text", text: `FY${NBSP}2026E` }] },
        ],
      },
      { type: "text", text: " " },
      {
        type: "span",
        style: { color: "positive", tnum: true },
        runs: [{ type: "text", text: `-${WJ}$3.4B` }],
      },
      { type: "text", text: " " },
      {
        type: "link",
        href,
        runs: [{ type: "text", text: `See $42${WJ}/${WJ}sh memo` }],
      },
      { type: "text", text: " p." },
      { type: "pageNumber" },
      { type: "text", text: "/" },
      { type: "totalPages" },
      { type: "text", text: " ref " },
      { type: "pageRef", targetId: "sec-FY-2026E" },
    ]);

    // Idempotent over InlineSpec[] as well.
    expect(applyFinancialInlines(runs)).toStrictEqual(runs);
    expect(applyFinancialInlines("$42/sh")).toStrictEqual([
      { type: "text", text: `$42${WJ}/${WJ}sh` },
    ]);
    expect(applyFinancialInlines(pageRef("p-1"))).toStrictEqual([
      { type: "pageRef", targetId: "p-1" },
    ]);
  });

  it("uppercases deterministically without locale dependence and preserves /SH per-share rules", () => {
    expect(upper("q4 · draft")).toBe("Q4 · DRAFT");
    expect(upper("istanbul")).toBe("ISTANBUL");
    expect(upper("")).toBe("");

    const upperFinancial = applyFinancialTextRules(upper("($/sh) in fy 2026e"));
    expect(upperFinancial).toBe(`($${WJ}/${WJ}SH) IN FY${NBSP}2026E`);
    expect(applyFinancialTextRules(upperFinancial)).toBe(upperFinancial);
    expect(applyFinancialTextRules("$42/SH")).toBe(`$42${WJ}/${WJ}SH`);
    expect(applyFinancialTextRules("bash/SH")).toBe("bash/SH");
  });

  it("rejects cyclic inline graphs while allowing shared DAG inline nodes", () => {
    const shared = strong("$42/sh");
    expect(applyFinancialInlines([shared, " and ", shared])).toStrictEqual([
      { type: "strong", runs: [{ type: "text", text: `$42${WJ}/${WJ}sh` }] },
      { type: "text", text: " and " },
      { type: "strong", runs: [{ type: "text", text: `$42${WJ}/${WJ}sh` }] },
    ]);

    const cyclicRuns: unknown[] = [];
    const cyclicInline = { type: "strong", runs: cyclicRuns };
    cyclicRuns.push(cyclicInline);
    expectInvalidValue(
      () => Reflect.apply(applyFinancialInlines, undefined, [cyclicInline]),
      "runs[0].runs[0]",
    );

    const cyclicArray: unknown[] = [];
    cyclicArray.push(cyclicArray);
    expectInvalidValue(
      () => Reflect.apply(applyFinancialInlines, undefined, [cyclicArray]),
      "runs[0]",
    );
  });

  it("rejects malformed runtime arguments including null-prototype objects with F10Error(INVALID_VALUE)", () => {
    expectInvalidValue(() => Reflect.apply(upper, undefined, [123]), "value");
    expectInvalidValue(() => Reflect.apply(applyFinancialTextRules, undefined, [null]), "value");
    expectInvalidValue(
      () => Reflect.apply(applyFinancialInlines, undefined, [{ type: "unknown" }]),
      "runs[0].type",
    );
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(applyFinancialInlines, undefined, [{ type: nullProto }]),
      "runs[0].type",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(applyFinancialInlines, undefined, [
          { type: "span", style: { bad: 1 }, runs: [] },
        ]),
      "runs[0].style.bad",
    );
  });
});
