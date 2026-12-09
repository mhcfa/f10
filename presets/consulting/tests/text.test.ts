import { describe, expect, it } from "vitest";

import {
  box,
  emph,
  image,
  isF10Error,
  link,
  pageNumber,
  pageRef,
  row,
  rule,
  span,
  stack,
  strong,
  sup,
  text,
  textRun,
  totalPages,
} from "f10-engine";

import { applyFinancialInlines, applyFinancialTextRules, upper } from "../src/index.js";
import {
  isInlineSpecCandidate,
  isNodeSpecCandidate,
  replaceInlineSpacesWithNbsp,
  uppercaseFinancialInlines,
} from "../src/text.js";

const WJ = "\u2060";
const NBSP = "\u00A0";

function expectInvalidValue(fn: () => unknown, astPath?: string, messageSubstring?: string): void {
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
    if (messageSubstring !== undefined) {
      expect(caught.message).toContain(messageSubstring);
    }
  }
}

describe("financial text rules, uppercasing, inline/node discriminators, and NBSP helper", () => {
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
      span({ textStyle: "kpiDelta", color: "positive", tnum: true }, "-$3.4B"),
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
        style: { textStyle: "kpiDelta", color: "positive", tnum: true },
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
          { type: "span", style: { textStyle: 42 }, runs: [{ type: "text", text: "x" }] },
        ]),
      "runs[0].style.textStyle",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(applyFinancialInlines, undefined, [
          { type: "span", style: { bad: 1 }, runs: [] },
        ]),
      "runs[0].style.bad",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(applyFinancialInlines, undefined, [
          { type: "text", text: "hybrid", textStyle: "body" },
        ]),
      "runs[0]",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(applyFinancialInlines, undefined, [{ type: "text", text: "h", runs: [] }]),
      "runs[0]",
    );
    expectInvalidValue(
      () => Reflect.apply(applyFinancialInlines, undefined, [text("body", "node")]),
      "runs[0]",
      "expected inline text run, got node property `textStyle`/`runs`",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(applyFinancialInlines, undefined, [
          { type: "text", text: "hybrid", textStyle: "body" },
        ]),
      "runs[0]",
      "cannot combine inline `text` with node `textStyle`/`runs`",
    );
  });

  it("discriminates core NodeSpec and InlineSpec candidates disjointly including text tag", () => {
    const nodeSamples: readonly object[] = [
      box(),
      stack([]),
      row([]),
      { type: "grid" },
      { type: "layer" },
      text("body", "hello"),
      { type: "text", textStyle: "body" },
      { type: "text", runs: [] },
      { type: "list" },
      { type: "table" },
      image("logo"),
      { type: "chart" },
      rule("horizontal", { weight: 1, color: "primary" }),
    ];
    for (const sample of nodeSamples) {
      expect(isNodeSpecCandidate(sample)).toBe(true);
      expect(isInlineSpecCandidate(sample)).toBe(false);
    }

    const inlineSamples: readonly object[] = [
      textRun("hello"),
      strong("bold"),
      emph("ital"),
      sup("1"),
      link("https://example.com", "link"),
      span({ weight: 600 }, "s"),
      pageNumber(),
      totalPages(),
      pageRef("p1"),
    ];
    for (const sample of inlineSamples) {
      expect(isInlineSpecCandidate(sample)).toBe(true);
      expect(isNodeSpecCandidate(sample)).toBe(false);
    }

    const nullTag: unknown = Object.create(null);
    const neitherSamples: readonly object[] = [
      { type: "text" },
      { type: "text", text: "hybrid", textStyle: "body" },
      { type: "text", text: "hybrid", runs: [] },
      { type: "text", text: "hybrid", textStyle: "body", runs: [] },
      { type: "branding", title: "Acme" },
      { type: "tracker", text: "01" },
      { type: "sticker", runs: [] },
      { type: "footer" },
      { type: "disclaimer", runs: [] },
      { type: "source", cite: [] },
      { type: "unknown" },
      { type: nullTag },
      {},
    ];
    for (const sample of neitherSamples) {
      expect(isNodeSpecCandidate(sample)).toBe(false);
      expect(isInlineSpecCandidate(sample)).toBe(false);
    }

    // Inherited prototype `textStyle` must not disqualify a valid inline text run.
    const inheritedInline: unknown = Object.assign(Object.create({ textStyle: "body" }), {
      type: "text",
      text: "clean",
    });
    expect(typeof inheritedInline === "object" && inheritedInline !== null).toBe(true);
    if (typeof inheritedInline === "object" && inheritedInline !== null) {
      expect(isInlineSpecCandidate(inheritedInline)).toBe(true);
      expect(isNodeSpecCandidate(inheritedInline)).toBe(false);
    }
  });

  it("replaces ASCII spaces with NBSP recursively while preserving newlines, href, and targetId", () => {
    const href = "https://example.com/a b?c=1";
    const input = [
      textRun("+420 bps\nYoY"),
      strong("vs prior year"),
      emph(["q/q ", sup("1 a")]),
      span({ color: "positive", tnum: true }, "net +2 pts"),
      link(href, "see note 1"),
      pageNumber(),
      totalPages(),
      pageRef("sec 1"),
    ];
    expect(replaceInlineSpacesWithNbsp(input)).toStrictEqual([
      { type: "text", text: `+420${NBSP}bps\nYoY` },
      { type: "strong", runs: [{ type: "text", text: `vs${NBSP}prior${NBSP}year` }] },
      {
        type: "emph",
        runs: [
          { type: "text", text: `q/q${NBSP}` },
          { type: "sup", runs: [{ type: "text", text: `1${NBSP}a` }] },
        ],
      },
      {
        type: "span",
        style: { color: "positive", tnum: true },
        runs: [{ type: "text", text: `net${NBSP}+2${NBSP}pts` }],
      },
      {
        type: "link",
        href,
        runs: [{ type: "text", text: `see${NBSP}note${NBSP}1` }],
      },
      { type: "pageNumber" },
      { type: "totalPages" },
      { type: "pageRef", targetId: "sec 1" },
    ]);
  });

  it("uppercases text runs before applyFinancialTextRules recursively while preserving href, style, and targetId", () => {
    const href = "https://example.com/aBc?foo=Bar";
    const style = { color: "secondary", tnum: true } as const;
    const input = [
      textRun("fy 2026e +$12m/sh"),
      strong("q4 2026"),
      emph(["cy 2025 ", sup("note a")]),
      span(style, "outperform"),
      link(href, "read more"),
      pageNumber(),
      totalPages(),
      pageRef("AppendixPage"),
    ];
    expect(uppercaseFinancialInlines(input)).toStrictEqual([
      { type: "text", text: `FY${NBSP}2026E +${WJ}$12M/SH` },
      { type: "strong", runs: [{ type: "text", text: `Q4${NBSP}2026` }] },
      {
        type: "emph",
        runs: [
          { type: "text", text: `CY${NBSP}2025 ` },
          { type: "sup", runs: [{ type: "text", text: "NOTE A" }] },
        ],
      },
      { type: "span", style, runs: [{ type: "text", text: "OUTPERFORM" }] },
      { type: "link", href, runs: [{ type: "text", text: "READ MORE" }] },
      { type: "pageNumber" },
      { type: "totalPages" },
      { type: "pageRef", targetId: "AppendixPage" },
    ]);
    // Verify per-share unit rule also fires when uppercasing `$42/sh`.
    expect(uppercaseFinancialInlines([textRun("$42/sh")])).toStrictEqual([
      { type: "text", text: `$42${WJ}/${WJ}SH` },
    ]);
  });
});
