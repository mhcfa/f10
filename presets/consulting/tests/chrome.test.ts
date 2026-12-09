import { describe, expect, it } from "vitest";

import {
  assetBytes,
  box,
  builtDocument,
  extendTheme,
  image,
  isF10Error,
  linearGradient,
  link,
  pageNumber,
  pageRef,
  row,
  stack,
  strong,
  text,
  textRun,
  totalPages,
} from "f10-engine";
import type { BoxSpec, NodeSpec, RowSpec, StackSpec, TextSpec } from "f10-engine";
import { compile } from "f10-engine/node";

import {
  CONSULTING_DARK_16X9,
  CONSULTING_LIGHT_16X9,
  CONSULTING_LIGHT_4X5,
  createConsulting,
} from "../src/index.js";

const c = createConsulting();
const c45 = createConsulting("4:5");

const LOGO_SVG_4X1 = new TextEncoder().encode(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 10"><rect width="40" height="10" fill="#00356B"/></svg>',
);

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

function expectRow(node: NodeSpec | undefined): RowSpec {
  expect(node?.type).toBe("row");
  if (node?.type !== "row") {
    throw new Error(`expected RowSpec, got ${String(node?.type)}`);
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

describe("document, page, page-owned headers, and typed chrome (Scenarios 1, 4-7)", () => {
  it("populates defaultPageSize, themes, defaultTheme, and merges custom themes", () => {
    const accentTheme = extendTheme(CONSULTING_LIGHT_16X9, {
      colors: { primary: "#123456" },
    });
    const doc = c.document({
      metadata: { title: "Board Update", author: "Strategy Team" },
      themes: { accent: accentTheme },
      defaultTheme: "dark",
      pages: [false, null, c.page({}, text("body", "Hello")), undefined],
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
    const overridden = c.document({
      themes: { light: customLight, dark: customDark },
      pages: [c.page()],
    });
    expect(overridden.themes.light?.colors.primary).toBe("#0A1B2C");
    expect(overridden.themes.dark?.colors.primary).toBe("#9AC8F5");

    const portrait = c45.document({
      pages: [c45.page()],
    });
    expect(portrait.defaultPageSize).toStrictEqual({ width: 540, height: 675 });
    expect(portrait.defaultTheme).toBe("light");
    expect(portrait.themes.light).toStrictEqual(CONSULTING_LIGHT_4X5);
  });

  it("defaults page fill to canvas and allows explicit fill overrides", () => {
    const plain = c.page({ id: "p1", theme: "dark", bookmark: "Intro", pageNumber: "i" });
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
    const custom = c.page({ fill: grad, label: "custom-shell" });
    expect(custom.fill).toStrictEqual(grad);
    expect(custom.root?.label).toBe("custom-shell");
  });

  it("constructs frozen branding, tracker, sticker, source, footer, and disclaimer chrome", () => {
    const b1 = c.branding("Acme Partners", "Equity research");
    expect(b1).toStrictEqual({
      type: "branding",
      title: "Acme Partners",
      subtitle: "Equity research",
    });
    expect(Object.isFrozen(b1)).toBe(true);
    expect(c.branding({ subtitle: "Q4 update" })).toStrictEqual({
      type: "branding",
      subtitle: "Q4 update",
    });

    expect(c.tracker("01 · overview")).toStrictEqual({ type: "tracker", text: "01 · overview" });
    const st = c.sticker("confidential");
    expect(st).toStrictEqual({
      type: "sticker",
      runs: [{ type: "text", text: "confidential" }],
    });
    expect(Object.isFrozen(st)).toBe(true);

    const s1 = c.source("Company filings FY 2026E");
    expect(s1.type).toBe("source");
    expect(s1.note).toBeUndefined();
    expect(s1.noteLabel).toBeUndefined();
    expect(s1.sourceLabel).toBeUndefined();
    expect(s1.cite).toStrictEqual([{ type: "text", text: "Company filings FY\u00A02026E" }]);

    const s2 = c.source(strong("Inline cite"));
    expect(s2.cite).toStrictEqual([strong("Inline cite")]);

    const s3 = c.source({ note: "Adjusted for +$12M one-off.", cite: "10-K" });
    expect(s3.note).toStrictEqual([{ type: "text", text: "Adjusted for +\u2060$12M one-off." }]);
    expect(s3.cite).toStrictEqual([{ type: "text", text: "10-K" }]);

    expect(c.footer({ source: s1, pageNumber: "pageOfTotal" })).toStrictEqual({
      type: "footer",
      source: s1,
      pageNumber: "pageOfTotal",
    });
    expect(c.disclaimer(["For ", strong("internal"), " use only."]).type).toBe("disclaimer");
  });

  it("renders localizable source() noteLabel and sourceLabel without punctuation sniffing (Scenario 6)", () => {
    const localized = c.source({
      note: "Bereinigte Werte.",
      cite: "Geschäftsbericht FY 2026E",
      noteLabel: "Hinweis:",
      sourceLabel: "Quelle FY 2026E",
    });
    expect(localized).toStrictEqual({
      type: "source",
      note: [{ type: "text", text: "Bereinigte Werte." }],
      cite: [{ type: "text", text: "Geschäftsbericht FY\u00A02026E" }],
      noteLabel: "Hinweis:",
      sourceLabel: "Quelle FY 2026E",
    });

    const pLocalized = c.page({
      bottom: c.footer({ source: localized, pageNumber: "page" }),
    });
    const botBand = expectBox(expectStack(expectBox(pLocalized.root).child).children[2]?.node);
    const botRow = expectRow(botBand.child);
    const sourceNode = expectText(botRow.children[0]?.node);
    expect(sourceNode.runs).toStrictEqual([
      strong("Hinweis:"),
      textRun(" "),
      textRun("Bereinigte Werte."),
      textRun("\n"),
      strong("Quelle FY\u00A02026E"),
      textRun(" "),
      textRun("Geschäftsbericht FY\u00A02026E"),
    ]);

    const pDefault = c.page({
      bottom: c.footer({ source: c.source({ note: "Pro forma.", cite: "10-K" }) }),
    });
    const defSource = expectText(
      expectBox(expectStack(expectBox(pDefault.root).child).children[2]?.node).child,
    );
    expect(defSource.runs).toStrictEqual([
      strong("Note:"),
      textRun(" "),
      textRun("Pro forma."),
      textRun("\n"),
      strong("Source:"),
      textRun(" "),
      textRun("10-K"),
    ]);

    const pCiteOnly = c.page({
      bottom: c.footer({ source: c.source({ cite: "SEC 10-K", sourceLabel: "Data:" }) }),
    });
    const citeOnlySource = expectText(
      expectBox(expectStack(expectBox(pCiteOnly.root).child).children[2]?.node).child,
    );
    expect(citeOnlySource.runs).toStrictEqual([strong("Data:"), textRun(" "), textRun("SEC 10-K")]);

    const compiled = compile(c.document({ pages: [pLocalized, pDefault, pCiteOnly] }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
    } finally {
      compiled.dispose();
    }

    expectInvalidValue(() => c.source({ cite: "10-K", sourceLabel: "   " }), "source.sourceLabel");
    expectInvalidValue(
      () => c.source({ note: "Adjusted.", cite: "10-K", noteLabel: "" }),
      "source.noteLabel",
    );
    expectInvalidValue(() => c.source({ cite: "10-K", noteLabel: "Note:" }), "source.noteLabel");
    expectInvalidValue(
      () =>
        Reflect.apply(c.footer, undefined, [
          { source: { type: "source", cite: [textRun("10-K")], noteLabel: "Note:" } },
        ]),
      "footer.source.noteLabel",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          {
            bottom: {
              type: "footer",
              source: { type: "source", cite: [textRun("10-K")], noteLabel: "Note:" },
            },
          },
        ]),
      "bottom.source.noteLabel",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          {
            bottom: {
              type: "footer",
              source: { type: "source", cite: [textRun("10-K")], sourceLabel: " " },
            },
          },
        ]),
      "bottom.source.sourceLabel",
    );
  });

  it("renders page-owned eyebrow, title, lead, and titleBand on custom stacks in 16:9 and 4:5 (Scenarios 4 & 5)", () => {
    const wideEyebrowPage = c.page(
      {
        eyebrow: "section 01 · fy 2026e ($/sh)",
        title: "Custom non-grid page",
        lead: "Lead narrative.",
      },
      stack({ gap: 6 }, [c.p("Bespoke layout body")]),
    );
    const wideStack = expectStack(expectBox(wideEyebrowPage.root).child);
    // topBand + fixed header box + flex(1, body) + botBand
    expect(wideStack.children).toHaveLength(4);
    const wideHeaderBox = expectBox(wideStack.children[1]?.node);
    expect(wideHeaderBox.height).toBe(85.5);
    const wideHeaderStack = expectStack(wideHeaderBox.child);
    const eyebrowNode = expectText(wideHeaderStack.children[0]?.node);
    expect(eyebrowNode.textStyle).toBe("tracker");
    expect(eyebrowNode.color).toBe("secondary");
    expect(eyebrowNode.runs).toStrictEqual([
      { type: "text", text: "SECTION 01 · FY\u00A02026E ($\u2060/\u2060SH)" },
    ]);
    expect(expectBox(wideHeaderStack.children[1]?.node).height).toBe(3);
    expect(expectText(wideHeaderStack.children[2]?.node).textStyle).toBe("slideTitle");
    expect(expectBox(wideHeaderStack.children[3]?.node).height).toBe(7.5);
    expect(expectText(wideHeaderStack.children[4]?.node).textStyle).toBe("lead");

    const wideAutoPage = c.page(
      { title: "Short title", titleBand: "auto" },
      stack({}, [c.p("Auto body")]),
    );
    const wideUnheadedPage = c.page({}, stack({}, [c.p("Full height body")]));

    const compiledWide = compile(
      c.document({ pages: [wideEyebrowPage, wideAutoPage, wideUnheadedPage] }),
    );
    try {
      expect(compiledWide.diagnostics()).toStrictEqual([]);
      const mdFixed = compiledWide.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const mdAuto = compiledWide.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      const mdUnheaded = compiledWide.toMarkdown("layout", { pages: [3], wrappers: "expanded" });
      expect(mdFixed).toContain("900x85.5pt");
      expect(mdFixed).toContain("900x387pt");
      expect(mdAuto).toContain("900x32.5pt");
      expect(mdAuto).toContain("900x432.5pt");
      expect(mdUnheaded).toContain("900x472.5pt");
    } finally {
      compiledWide.dispose();
    }

    const portraitEyebrowPage = c45.page(
      { eyebrow: "briefing", title: "Portrait header" },
      stack({}, [c45.p("Body")]),
    );
    const pHeaderStack = expectStack(
      expectBox(expectStack(expectBox(portraitEyebrowPage.root).child).children[1]?.node).child,
    );
    expect(expectBox(pHeaderStack.children[1]?.node).height).toBe(4);
    const portraitAutoPage = c45.page(
      { title: "Portrait auto", titleBand: "auto" },
      stack({}, [c45.p("Body")]),
    );
    const portraitUnheadedPage = c45.page({}, stack({}, [c45.p("Body")]));

    const compiledPortrait = compile(
      c45.document({ pages: [portraitEyebrowPage, portraitAutoPage, portraitUnheadedPage] }),
    );
    try {
      expect(compiledPortrait.diagnostics()).toStrictEqual([]);
      const mdFixed = compiledPortrait.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      const mdAuto = compiledPortrait.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      const mdUnheaded = compiledPortrait.toMarkdown("layout", {
        pages: [3],
        wrappers: "expanded",
      });
      expect(mdFixed).toContain("468x150pt");
      expect(mdFixed).toContain("468x441pt");
      expect(mdAuto).toContain("468x45.8pt");
      expect(mdAuto).toContain("468x535.3pt");
      expect(mdUnheaded).toContain("468x591pt");
    } finally {
      compiledPortrait.dispose();
    }

    // Scenario 5: invalid dependent page header options.
    expectInvalidValue(() => c.page({ eyebrow: "No title" }), "eyebrow");
    expectInvalidValue(() => c.page({ lead: "No title" }), "lead");
    expectInvalidValue(() => c.page({ titleBand: "auto" }), "titleBand");
    expectInvalidValue(() => c.page({ title: "  " }), "title");
    expectInvalidValue(() => c.page({ title: "Valid", eyebrow: "   " }), "eyebrow");
    expectInvalidValue(() => c.page({ title: "Valid", lead: " " }), "lead");
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ title: "Valid", titleBand: "bogus" }]),
      "titleBand",
    );
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ title: "Valid", titleBand: nullProto }]),
      "titleBand",
    );
    const inheritedPageOpts: unknown = Object.create({
      eyebrow: "polluted",
      lead: "polluted",
      titleBand: "auto",
    });
    const parsedInheritedPage: unknown = Reflect.apply(c.page, undefined, [inheritedPageOpts]);
    expect(parsedInheritedPage).toBeDefined();
  });

  it("supports NodeSpec escape hatches in top.left and top.right with flush-left image aspect and strict rejection (Scenario 7)", () => {
    const logoPage = c.page(
      {
        top: {
          left: image("logo", { height: 14, label: "header-logo" }),
          right: box(
            {
              fill: "surface",
              padding: { top: 2, right: 6, bottom: 2, left: 6 },
              radius: 2,
              label: "header-pill",
            },
            text("tracker", "INTERNAL"),
          ),
        },
      },
      c.p("Logo header body"),
    );

    const topBand = expectBox(expectStack(expectBox(logoPage.root).child).children[0]?.node);
    const topRow = expectRow(topBand.child);
    // Custom top.left wraps in box({ align: "start", valign: "end" }, left) inside flex(1, ...).
    expect(topRow.children[0]?.size).toStrictEqual({ type: "flex", weight: 1 });
    const leftGuard = expectBox(topRow.children[0]?.node);
    expect(leftGuard.align).toBe("start");
    expect(leftGuard.valign).toBe("end");
    expect(leftGuard.child?.label).toBe("header-logo");
    // Custom top.right sits directly in the trailing auto slot.
    expect(topRow.children[1]?.size).toStrictEqual({ type: "auto" });
    expect(topRow.children[1]?.node.label).toBe("header-pill");

    // Branding / tracker keep direct flex(1, ...) placement without extra guard box.
    const trackerPage = c.page({ top: { left: c.tracker("01 · overview") } });
    const trackerRow = expectRow(
      expectBox(expectStack(expectBox(trackerPage.root).child).children[0]?.node).child,
    );
    expect(trackerRow.children[0]?.node.type).toBe("text");

    const rowAndTextPage = c.page(
      {
        top: {
          left: row({ gap: 6, valign: "center" }, [
            box({ width: 6, height: 6, fill: "primary" }),
            text("tracker", "CUSTOM MARK"),
          ]),
          right: text("tracker", "CUSTOM RIGHT", { align: "end" }),
        },
      },
      c.p("Row header body"),
    );

    const compiled = compile(
      builtDocument({
        spec: c.document({ pages: [logoPage, rowAndTextPage] }),
        assets: { logo: assetBytes(LOGO_SVG_4X1) },
      }),
    );
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      const md = compiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
      // 4:1 SVG at height 14pt keeps exact 56x14pt aspect ratio flush-left at x = padX (30).
      expect(md).toContain("[30,4 56x14pt]");
    } finally {
      compiled.dispose();
    }

    // Strict rejection for misplaced chrome, inline textRun, hybrid text, and unknown tags.
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { left: c.sticker("a") } }]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: c.tracker("a") } }]),
      "top.right.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: c.branding("a") } }]),
      "top.right.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { left: textRun("inline") } }]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: textRun("inline") } }]),
      "top.right.type",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          { top: { left: { type: "text", text: "x", textStyle: "tracker" } } },
        ]),
      "top.left.type",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          { top: { right: { type: "text", text: "x", textStyle: "tracker" } } },
        ]),
      "top.right.type",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          { top: { left: { type: "text", text: "x", runs: [] } } },
        ]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { left: { type: "text" } } }]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: { type: "unknown" } } }]),
      "top.right.type",
    );
  });

  it("compiles pages with all chrome variants in 16:9, 4:5, and dark theme with zero diagnostics", () => {
    const p1 = c.page(
      {
        top: { left: c.branding("Acme Capital", "q4 2026 review"), right: c.sticker("draft") },
        bottom: c.footer({
          source: c.source({ note: "Pro forma basis.", cite: "Company filings" }),
          pageNumber: "pageOfTotal",
        }),
      },
      text("body", "Light slide body"),
    );

    const p2 = c.page(
      {
        theme: "dark",
        top: { left: c.tracker("02 · valuation") },
        bottom: c.footer({ pageNumber: "page" }),
      },
      text("body", "Dark slide body"),
    );

    const p3 = c.page(
      {
        top: { right: c.sticker("confidential") },
        bottom: c.disclaimer("This presentation is for informational purposes only."),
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

    const compiledWide = compile(c.document({ pages: [p1, p2, p3] }));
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
      c45.document({
        pages: [
          c45.page(
            {
              top: { left: c45.branding("Acme", "briefing"), right: c45.sticker("q4") },
              bottom: c45.footer({ source: c45.source("Bloomberg"), pageNumber: "page" }),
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
    expectInvalidValue(() => c.branding({}), "branding");
    expectInvalidValue(() => c.branding("   "), "branding.title");
    expectInvalidValue(() => c.branding("Acme", "  "), "branding.subtitle");
    expectInvalidValue(() => c.tracker(" "), "tracker.text");
    expectInvalidValue(() => c.sticker(""), "sticker.runs");
    expectInvalidValue(() => c.source("  "), "source.cite");
    expectInvalidValue(() => c.source({ cite: "" }), "source.cite");
    expectInvalidValue(() => c.source({ note: "  ", cite: "Filings" }), "source.note");
    expectInvalidValue(
      () => Reflect.apply(c.source, undefined, [{ note: "only note" }]),
      "source.cite",
    );
    expectInvalidValue(
      () => Reflect.apply(c.source, undefined, [text("body", "not inline")]),
      "source.cite[0]",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.source, undefined, [
          { type: "text", text: "hybrid", textStyle: "body", cite: "10-K" },
        ]),
      "source.cite[0]",
    );
    expectInvalidValue(
      () => Reflect.apply(c.source, undefined, [c.disclaimer("not inline")]),
      "source.cite[0].type",
    );
    expectInvalidValue(() => c.footer({}), "footer");
    expectInvalidValue(
      () => Reflect.apply(c.footer, undefined, [{ pageNumber: "roman" }]),
      "footer.pageNumber",
    );
    expectInvalidValue(() => c.disclaimer("  "), "disclaimer.runs");
    expectInvalidValue(() => c.page({ top: {} }), "top");
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ bottom: { type: "footer" } }]),
      "bottom",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ bottom: { type: "other" } }]),
      "bottom.type",
    );
    expectInvalidValue(() => Reflect.apply(c.document, undefined, [{ pages: "bad" }]), "pages");
    expectInvalidValue(
      () => Reflect.apply(c.document, undefined, [{ metadata: null, pages: [c.page()] }]),
      "metadata",
    );

    // Null-prototype values throw F10Error("INVALID_VALUE"), never TypeError.
    const nullProto: unknown = Object.create(null);
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { left: { type: nullProto } } }]),
      "top.left.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: { type: nullProto } } }]),
      "top.right.type",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ bottom: { type: nullProto } }]),
      "bottom.type",
    );

    // Inherited prototype `type`/`note`/`noteLabel`/`sourceLabel` on source options are ignored.
    const inheritedSource: unknown = Object.assign(
      Object.create({ type: "text", note: "polluted", noteLabel: "bad:", sourceLabel: "bad:" }),
      { cite: "Company 10-K" },
    );
    const parsedInherited: unknown = Reflect.apply(c.source, undefined, [inheritedSource]);
    expect(parsedInherited).toStrictEqual({
      type: "source",
      cite: [{ type: "text", text: "Company 10-K" }],
    });

    // Inherited prototype pass-through options on page() are ignored.
    const inheritedPageShell: unknown = Object.create({
      id: "polluted-id",
      size: { width: 100, height: 100 },
      fill: "surface",
      pageNumber: "X",
      bookmark: "Polluted",
      theme: "dark",
      label: "polluted-label",
    });
    const parsedShell: unknown = Reflect.apply(c.page, undefined, [inheritedPageShell]);
    expect(typeof parsedShell === "object" && parsedShell !== null).toBe(true);
    if (typeof parsedShell === "object" && parsedShell !== null) {
      expect(Reflect.get(parsedShell, "id")).toBeUndefined();
      expect(Reflect.get(parsedShell, "size")).toBeUndefined();
      expect(Reflect.get(parsedShell, "fill")).toStrictEqual({ type: "solid", color: "canvas" });
      expect(Reflect.get(parsedShell, "pageNumber")).toBeUndefined();
      expect(Reflect.get(parsedShell, "bookmark")).toBeUndefined();
      expect(Reflect.get(parsedShell, "theme")).toBeUndefined();
      const shellRoot: unknown = Reflect.get(parsedShell, "root");
      expect(typeof shellRoot === "object" && shellRoot !== null).toBe(true);
      if (typeof shellRoot === "object" && shellRoot !== null) {
        expect(Reflect.get(shellRoot, "label")).toBeUndefined();
      }
    }

    // Own option getters are evaluated once, and inherited document options are ignored.
    let idReads = 0;
    const pageWithGetter = c.page({
      get id() {
        idReads += 1;
        return "single-read";
      },
    });
    expect(pageWithGetter.id).toBe("single-read");
    expect(idReads).toBe(1);

    const inheritedDocOpts: unknown = Object.assign(Object.create({ defaultTheme: "dark" }), {
      pages: [c.page()],
    });
    const parsedDoc: unknown = Reflect.apply(c.document, undefined, [inheritedDocOpts]);
    expect(typeof parsedDoc === "object" && parsedDoc !== null).toBe(true);
    if (typeof parsedDoc === "object" && parsedDoc !== null) {
      expect(Reflect.get(parsedDoc, "defaultTheme")).toBe("light");
    }
  });

  it("labels active chrome boxes deterministically and leaves omitted spacer bands unlabeled (Scenario 5)", () => {
    const barePage = c.page({}, text("body", "Unchromed"));
    const bareStack = expectStack(expectBox(barePage.root).child);
    expect(expectBox(bareStack.children[0]?.node).label).toBeUndefined();
    expect(expectBox(bareStack.children[2]?.node).label).toBeUndefined();

    const fullFooterPage = c.page(
      {
        top: { left: c.tracker("01 · top") },
        title: "Fixed Header",
        bottom: c.footer({ pageNumber: "page" }),
      },
      text("body", "Body"),
    );
    const fullStack = expectStack(expectBox(fullFooterPage.root).child);
    expect(expectBox(fullStack.children[0]?.node).label).toBe("chrome-top");
    expect(expectBox(fullStack.children[1]?.node).label).toBe("chrome-header");
    expect(expectBox(fullStack.children[3]?.node).label).toBe("chrome-footer");

    const autoDiscPage = c.page(
      {
        title: "Auto Header",
        titleBand: "auto",
        bottom: c.disclaimer("Legal copy."),
      },
      text("body", "Body"),
    );
    const autoStack = expectStack(expectBox(autoDiscPage.root).child);
    expect(expectBox(autoStack.children[0]?.node).label).toBeUndefined();
    expect(expectBox(autoStack.children[1]?.node).label).toBe("chrome-header");
    expect(expectBox(autoStack.children[4]?.node).label).toBe("chrome-disclaimer");

    // Compile failing children inside each active chrome band and verify `ancestorLabel`.
    const topOverflowPage = c.page({
      top: { left: box({ width: 100, height: 60, fill: "surface" }) },
    });
    const topLabeledTextPage = c.page({
      top: { right: text("tracker", "\u4E2D", { label: "custom-badge" }) },
    });
    const fixedHeaderOverflowPage = c.page({
      title: "Very tall fixed header ".repeat(25),
    });
    const autoHeaderMissingGlyphPage = c.page({
      title: "Auto header \u4E2D\u6587",
      titleBand: "auto",
    });
    const autoHeaderHorizOverflowPage = c.page({
      title: "UnbreakableToken".repeat(12),
      titleBand: "auto",
    });
    const footerOverflowPage = c.page({
      bottom: c.footer({
        source: c.source("Long source citation ".repeat(60)),
      }),
    });
    const disclaimerOverflowPage = c.page({
      bottom: c.disclaimer("Long legal disclaimer text ".repeat(80)),
    });

    const compiled = compile(
      c.document({
        pages: [
          topOverflowPage,
          topLabeledTextPage,
          fixedHeaderOverflowPage,
          autoHeaderMissingGlyphPage,
          autoHeaderHorizOverflowPage,
          footerOverflowPage,
          disclaimerOverflowPage,
        ],
      }),
    );
    try {
      const diags = compiled.diagnostics();
      const byPage = (pageNum: number) => diags.filter((d) => d.page === pageNum);

      // Page 1: chrome-top vertical overflow (emitted on chrome-top itself via `label` or child via `ancestorLabel`)
      expect(
        byPage(1).some(
          (d) =>
            d.code === "OVERFLOW" && (d.label === "chrome-top" || d.ancestorLabel === "chrome-top"),
        ),
      ).toBe(true);

      // Page 2: caller-supplied child label takes precedence over chrome-top ancestorLabel.
      const badgeDiag = byPage(2).find((d) => d.code === "MISSING_GLYPH");
      expect(badgeDiag?.label).toBe("custom-badge");
      expect(badgeDiag?.ancestorLabel).toBeUndefined();

      // Page 3: fixed header vertical overflow attributed to chrome-header
      expect(
        byPage(3).some(
          (d) =>
            d.code === "OVERFLOW" &&
            (d.label === "chrome-header" || d.ancestorLabel === "chrome-header"),
        ),
      ).toBe(true);

      // Page 4: auto header MISSING_GLYPH gets ancestorLabel "chrome-header"
      expect(
        byPage(4).some((d) => d.code === "MISSING_GLYPH" && d.ancestorLabel === "chrome-header"),
      ).toBe(true);

      // Page 5: auto header horizontal OVERFLOW gets ancestorLabel "chrome-header"
      expect(
        byPage(5).some((d) => d.code === "OVERFLOW" && d.ancestorLabel === "chrome-header"),
      ).toBe(true);

      // Page 6: footer overflow attributed to chrome-footer
      expect(
        byPage(6).some(
          (d) =>
            d.code === "OVERFLOW" &&
            (d.label === "chrome-footer" || d.ancestorLabel === "chrome-footer"),
        ),
      ).toBe(true);

      // Page 7: disclaimer overflow attributed to chrome-disclaimer
      expect(
        byPage(7).some(
          (d) =>
            d.code === "OVERFLOW" &&
            (d.label === "chrome-disclaimer" || d.ancestorLabel === "chrome-disclaimer"),
        ),
      ).toBe(true);
    } finally {
      compiled.dispose();
    }

    // Failing descendant inside each active band reports exact `ancestorLabel` (not `label`).
    const childDiagCompiled = compile(
      c.document({
        pages: [
          c.page({
            top: { left: c.tracker("top \u4E2D") },
            title: "Fixed \u4E2D",
            bottom: c.footer({ source: c.source("Footer \u4E2D") }),
          }),
          c.page({
            bottom: c.disclaimer("Disclaimer \u4E2D"),
          }),
        ],
      }),
    );
    try {
      const missingGlyphAncestors = childDiagCompiled
        .diagnostics()
        .filter((d) => d.code === "MISSING_GLYPH")
        .map((d) => d.ancestorLabel);
      expect(missingGlyphAncestors).toStrictEqual([
        "chrome-top",
        "chrome-header",
        "chrome-footer",
        "chrome-disclaimer",
      ]);
    } finally {
      childDiagCompiled.dispose();
    }
  });

  it("fits 3-line standard legal copy and 4-line disclaimer in stock 4:5 light and dark themes without OVERFLOW (Scenario 6)", () => {
    const standardLegalCopy =
      "For institutional investment committee review only. Fictional illustrative data created exclusively to demonstrate the f10 document compiler. Does not constitute an offer to sell, solicitation of an offer to buy, or investment recommendation regarding any security. Past performance does not guarantee future results.";
    const fourLineCopy =
      "Line one of legal disclosure for institutional review.\nLine two covering illustrative assumptions and model inputs.\nLine three noting no offer or solicitation regarding securities.\nLine four noting past performance does not guarantee future results.";
    const fiveLineCopy = `${fourLineCopy}\nLine five intentionally exceeding the 42pt net bottom band.`;

    expect(c45.profile.botBand).toBe(48);
    expect(c45.profile.containerHeight).toBe(591);
    expect(CONSULTING_LIGHT_4X5.textStyles["disclaimer"]?.size).toBe(8.5);
    expect(CONSULTING_LIGHT_4X5.textStyles["disclaimer"]?.leading).toBe(10.25);

    const okDoc = c45.document({
      pages: [
        c45.page({ theme: "light", bottom: c45.disclaimer(standardLegalCopy) }, c45.p("Light 3L")),
        c45.page({ theme: "dark", bottom: c45.disclaimer(standardLegalCopy) }, c45.p("Dark 3L")),
        c45.page({ theme: "light", bottom: c45.disclaimer(fourLineCopy) }, c45.p("Light 4L")),
        c45.page({ theme: "dark", bottom: c45.disclaimer(fourLineCopy) }, c45.p("Dark 4L")),
      ],
    });
    const compiledOk = compile(okDoc);
    try {
      expect(compiledOk.diagnostics()).toStrictEqual([]);
      expect(compiledOk.summary().canEmitPdf).toBe(true);
    } finally {
      compiledOk.dispose();
    }

    // Falsifiable boundary: 5 lines (51.25pt > 42pt net) overflows inside `chrome-disclaimer`.
    const overflowCompiled = compile(
      c45.document({
        pages: [c45.page({ bottom: c45.disclaimer(fiveLineCopy) }, c45.p("Too tall"))],
      }),
    );
    try {
      const diags = overflowCompiled.diagnostics();
      expect(
        diags.some(
          (d) =>
            d.code === "OVERFLOW" &&
            (d.label === "chrome-disclaimer" || d.ancestorLabel === "chrome-disclaimer"),
        ),
      ).toBe(true);
    } finally {
      overflowCompiled.dispose();
    }
  });

  it("supports InlinesInput in c.sticker() with uppercasing, dynamic page numbers, raw descriptors, and strict validation (Scenario 7)", () => {
    const plain = c.sticker("fy 2026e");
    expect(plain).toStrictEqual({ type: "sticker", runs: [{ type: "text", text: "fy 2026e" }] });
    expect(Object.isFrozen(plain)).toBe(true);

    const dynamic = c.sticker(["Outperform · ", pageNumber(), " / ", totalPages()]);
    expect(Object.isFrozen(dynamic)).toBe(true);

    const linked = c.sticker([link("https://example.com/aBc", "read more")]);
    const refOnly = c.sticker([pageRef("targetPage")]);
    const pageNumOnly = c.sticker([pageNumber()]);
    const rawSticker = { type: "sticker" as const, runs: [textRun("fy 2026e")] };

    const p1 = c.page({ top: { right: plain } }, c.p("p1"));
    const p2 = c.page({ top: { right: dynamic } }, c.p("p2"));
    const p3 = c.page({ top: { right: linked } }, c.p("p3"));
    const p4 = c.page({ top: { right: refOnly } }, c.p("p4"));
    const p5 = c.page(
      { id: "targetPage", pageNumber: "A-1", top: { right: pageNumOnly } },
      c.p("p5"),
    );
    const p6 = c.page({ top: { right: rawSticker } }, c.p("p6"));
    const pages = [p1, p2, p3, p4, p5, p6] as const;

    const getRightText = (pageSpec: typeof p1): TextSpec => {
      const topBox = expectBox(expectStack(expectBox(pageSpec.root).child).children[0]?.node);
      const topRow = expectRow(topBox.child);
      return expectText(topRow.children[1]?.node);
    };

    expect(getRightText(p1).runs).toStrictEqual([{ type: "text", text: "FY\u00A02026E" }]);
    expect(getRightText(p2).runs).toStrictEqual([
      { type: "text", text: "OUTPERFORM · " },
      { type: "pageNumber" },
      { type: "text", text: " / " },
      { type: "totalPages" },
    ]);
    expect(getRightText(p3).runs).toStrictEqual([
      {
        type: "link",
        href: "https://example.com/aBc",
        runs: [{ type: "text", text: "READ MORE" }],
      },
    ]);
    expect(getRightText(p4).runs).toStrictEqual([{ type: "pageRef", targetId: "targetPage" }]);
    expect(getRightText(p5).runs).toStrictEqual([{ type: "pageNumber" }]);
    // Raw `{ type: "sticker", runs }` renders identically to `c.sticker(...)`.
    expect(getRightText(p6).runs).toStrictEqual(getRightText(p1).runs);

    const compiled = compile(c.document({ pages }));
    try {
      expect(compiled.diagnostics()).toStrictEqual([]);
      const md2 = compiled.toMarkdown("layout", { pages: [2], wrappers: "expanded" });
      expect(md2).toContain("OUTPERFORM · 2 / 6");
      const md4 = compiled.toMarkdown("layout", { pages: [4], wrappers: "expanded" });
      expect(md4).toContain("A-1");
      const md5 = compiled.toMarkdown("layout", { pages: [5], wrappers: "expanded" });
      expect(md5).toContain("A-1");
    } finally {
      compiled.dispose();
    }

    // Fail-fast validation on empty, whitespace-only, non-array, and legacy `{ text }` shapes.
    expectInvalidValue(() => c.sticker("   "), "sticker.runs");
    expectInvalidValue(() => c.sticker([]), "sticker.runs");
    expectInvalidValue(() => c.sticker([null, false, "  "]), "sticker.runs");
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [{ top: { right: { type: "sticker", text: "old" } } }]),
      "top.right.runs",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [{ top: { right: { type: "sticker", runs: "nope" } } }]),
      "top.right.runs",
    );
    expectInvalidValue(
      () => Reflect.apply(c.page, undefined, [{ top: { right: { type: "sticker", runs: [] } } }]),
      "top.right.runs",
    );
    expectInvalidValue(
      () =>
        Reflect.apply(c.page, undefined, [
          { top: { right: { type: "sticker", runs: [textRun("   ")] } } },
        ]),
      "top.right.runs",
    );
  });
});
