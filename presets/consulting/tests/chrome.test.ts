import { describe, expect, it } from "vitest";

import { extendTheme, isF10Error, linearGradient, strong, text } from "f10";
import type { BoxSpec, NodeSpec, StackSpec } from "f10";
import { compile } from "f10/node";

import {
  CONSULTING_DARK_16X9,
  CONSULTING_LIGHT_16X9,
  CONSULTING_LIGHT_4X5,
  branding,
  consultingDocument,
  consultingPage,
  disclaimer,
  footer,
  source,
  sticker,
  tracker,
} from "../src/index.js";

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

describe("consultingDocument, consultingPage, and typed chrome (Scenario 7)", () => {
  it("populates defaultPageSize, themes, defaultTheme, and merges custom themes", () => {
    const accentTheme = extendTheme(CONSULTING_LIGHT_16X9, {
      colors: { primary: "#123456" },
    });
    const doc = consultingDocument({
      metadata: { title: "Board Update", author: "Strategy Team" },
      themes: { accent: accentTheme },
      defaultTheme: "dark",
      pages: [false, null, consultingPage({}, text("body", "Hello")), undefined],
    });

    expect(doc.defaultPageSize).toStrictEqual({ width: 960, height: 540 });
    expect(doc.defaultTheme).toBe("dark");
    expect(doc.metadata).toStrictEqual({ title: "Board Update", author: "Strategy Team" });
    expect(doc.themes.light).toStrictEqual(CONSULTING_LIGHT_16X9);
    expect(doc.themes.dark).toStrictEqual(CONSULTING_DARK_16X9);
    expect(doc.themes.accent?.colors.primary).toBe("#123456");
    expect(doc.pages).toHaveLength(1);

    const customLight = extendTheme(CONSULTING_LIGHT_16X9, { colors: { primary: "#0A1B2C" } });
    const customDark = extendTheme(CONSULTING_DARK_16X9, { colors: { primary: "#9AC8F5" } });
    const overridden = consultingDocument({
      themes: { light: customLight, dark: customDark },
      pages: [consultingPage()],
    });
    expect(overridden.themes.light?.colors.primary).toBe("#0A1B2C");
    expect(overridden.themes.dark?.colors.primary).toBe("#9AC8F5");

    const portrait = consultingDocument({
      format: "4:5",
      pages: [consultingPage({ format: "4:5" })],
    });
    expect(portrait.defaultPageSize).toStrictEqual({ width: 540, height: 675 });
    expect(portrait.defaultTheme).toBe("light");
    expect(portrait.themes.light).toStrictEqual(CONSULTING_LIGHT_4X5);
  });

  it("defaults consultingPage fill to canvas and allows explicit fill overrides", () => {
    const plain = consultingPage({ id: "p1", theme: "dark", bookmark: "Intro", pageNumber: "i" });
    expect(plain.fill).toStrictEqual({ type: "solid", color: "canvas" });
    expect(plain.id).toBe("p1");
    expect(plain.theme).toBe("dark");
    expect(plain.bookmark).toBe("Intro");
    expect(plain.pageNumber).toBe("i");

    const grad = linearGradient({
      start: { x: 0, y: 0 },
      end: { x: 0, y: 1 },
      stops: [
        { offset: 0, color: "#000000" },
        { offset: 1, color: "#333333" },
      ],
    });
    const custom = consultingPage({ fill: grad, label: "custom-shell" });
    expect(custom.fill).toStrictEqual(grad);
    expect(custom.root?.label).toBe("custom-shell");
  });

  it("constructs frozen branding, tracker, sticker, source, footer, and disclaimer chrome", () => {
    const b1 = branding("Acme Partners", "Equity research");
    expect(b1).toStrictEqual({
      type: "branding",
      title: "Acme Partners",
      subtitle: "Equity research",
    });
    expect(Object.isFrozen(b1)).toBe(true);
    expect(branding({ subtitle: "Q4 update" })).toStrictEqual({
      type: "branding",
      subtitle: "Q4 update",
    });

    expect(tracker("01 · overview")).toStrictEqual({ type: "tracker", text: "01 · overview" });
    expect(sticker("confidential")).toStrictEqual({ type: "sticker", text: "confidential" });

    const s1 = source("Company filings FY 2026E");
    expect(s1.type).toBe("source");
    expect(s1.note).toBeUndefined();
    expect(s1.cite).toStrictEqual([{ type: "text", text: "Company filings FY\u00A02026E" }]);

    const s2 = source(strong("Inline cite"));
    expect(s2.cite).toStrictEqual([strong("Inline cite")]);

    const s3 = source({ note: "Adjusted for +$12M one-off.", cite: "10-K" });
    expect(s3.note).toStrictEqual([{ type: "text", text: "Adjusted for +\u2060$12M one-off." }]);
    expect(s3.cite).toStrictEqual([{ type: "text", text: "10-K" }]);

    expect(footer({ source: s1, pageNumber: "pageOfTotal" })).toStrictEqual({
      type: "footer",
      source: s1,
      pageNumber: "pageOfTotal",
    });
    expect(disclaimer(["For ", strong("internal"), " use only."]).type).toBe("disclaimer");
  });

  it("compiles pages with all chrome variants in 16:9, 4:5, and dark theme with zero diagnostics", () => {
    const p1 = consultingPage(
      {
        top: { left: branding("Acme Capital", "q4 2026 review"), right: sticker("draft") },
        bottom: footer({
          source: source({ note: "Pro forma basis.", cite: "Company filings" }),
          pageNumber: "pageOfTotal",
        }),
      },
      text("body", "Light slide body"),
    );

    const p2 = consultingPage(
      {
        theme: "dark",
        top: { left: tracker("02 · valuation") },
        bottom: footer({ pageNumber: "page" }),
      },
      text("body", "Dark slide body"),
    );

    const p3 = consultingPage(
      {
        top: { right: sticker("confidential") },
        bottom: disclaimer("This presentation is for informational purposes only."),
      },
      text("body", "Disclaimer slide"),
    );

    const rootBox = expectBox(p1.root);
    expect(rootBox.padding).toStrictEqual({ top: 0, right: 30, bottom: 0, left: 30 });
    const rootStack = expectStack(rootBox.child);
    expect(rootStack.children).toHaveLength(3);
    const topBandBox = expectBox(rootStack.children[0]?.node);
    const botBandBox = expectBox(rootStack.children[2]?.node);
    expect(topBandBox.height).toBe(25.5);
    expect(botBandBox.height).toBe(42);

    // Disclaimer bottom chrome omits top rule stroke.
    const discStack = expectStack(expectBox(p3.root).child);
    const discBand = expectBox(discStack.children[2]?.node);
    expect(discBand.stroke).toBeUndefined();

    const compiledWide = compile(consultingDocument({ pages: [p1, p2, p3] }));
    try {
      expect(compiledWide.diagnostics()).toStrictEqual([]);
      expect(compiledWide.summary().canEmitPdf).toBe(true);
      const md = compiledWide.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      expect(md).toContain("900x25.5pt");
      expect(md).toContain("900x472.5pt");
      expect(md).toContain("900x42pt");
    } finally {
      compiledWide.dispose();
    }

    const compiledPortrait = compile(
      consultingDocument({
        format: "4:5",
        pages: [
          consultingPage(
            {
              format: "4:5",
              top: { left: branding("Acme", "briefing"), right: sticker("q4") },
              bottom: footer({ source: source("Bloomberg"), pageNumber: "page" }),
            },
            text("body", "Portrait body"),
          ),
        ],
      }),
    );
    try {
      expect(compiledPortrait.diagnostics()).toStrictEqual([]);
      const md = compiledPortrait.toMarkdown("layout", { wrappers: "expanded" });
      expect(md).toContain("468x36pt");
      expect(md).toContain("468x591pt");
      expect(md).toContain("468x48pt");
    } finally {
      compiledPortrait.dispose();
    }
  });

  it("fails fast with F10Error(INVALID_VALUE) on invalid runtime chrome inputs", () => {
    expectInvalidValue(() => branding({}), "branding");
    expectInvalidValue(() => branding("   "), "branding.title");
    expectInvalidValue(() => branding("Acme", "  "), "branding.subtitle");
    expectInvalidValue(() => tracker(" "), "tracker.text");
    expectInvalidValue(() => sticker(""), "sticker.text");
    expectInvalidValue(() => source("  "), "source.cite");
    expectInvalidValue(() => source({ cite: "" }), "source.cite");
    expectInvalidValue(() => source({ note: "  ", cite: "Filings" }), "source.note");
    expectInvalidValue(
      () => Reflect.apply(source, undefined, [{ note: "only note" }]),
      "source.cite",
    );
    expectInvalidValue(() => footer({}), "footer");
    expectInvalidValue(
      () => Reflect.apply(footer, undefined, [{ pageNumber: "roman" }]),
      "footer.pageNumber",
    );
    expectInvalidValue(() => disclaimer("  "), "disclaimer.runs");
    expectInvalidValue(() => consultingPage({ top: {} }), "top");
    expectInvalidValue(
      () =>
        Reflect.apply(consultingPage, undefined, [
          { top: { left: { type: "sticker", text: "a" } } },
        ]),
      "top.left.type",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(consultingPage, undefined, [
          { top: { right: { type: "tracker", text: "a" } } },
        ]),
      "top.right.type",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ bottom: { type: "footer" } }]),
      "bottom",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ bottom: { type: "other" } }]),
      "bottom.type",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingDocument, undefined, [{ pages: "bad" }]),
      "pages",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(consultingDocument, undefined, [
          { metadata: null, pages: [consultingPage()] },
        ]),
      "metadata",
    );

    // Null-prototype values throw F10Error("INVALID_VALUE"), never TypeError.
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ format: nullProto }]),
      "format",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ top: { left: { type: nullProto } } }]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ top: { right: { type: nullProto } } }]),
      "top.right.type",
    );
    expectInvalidValue(
      () => Reflect.apply(consultingPage, undefined, [{ bottom: { type: nullProto } }]),
      "bottom.type",
    );

    // Inherited prototype `note` on source options is ignored.
    const inheritedSource: unknown = Object.assign(Object.create({ note: "polluted" }), {
      cite: "Company 10-K",
    });
    const parsedInherited: unknown = Reflect.apply(source, undefined, [inheritedSource]);
    expect(parsedInherited).toStrictEqual({
      type: "source",
      cite: [{ type: "text", text: "Company 10-K" }],
    });
  });
});
