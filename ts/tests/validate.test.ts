import { describe, expect, it } from "vitest";

import { document, page, pageSize } from "../src/builders.js";
import { F10Error, isF10Error } from "../src/errors.js";
import { normalizeAxisLimitsInput } from "../src/shorthands.js";
import type { DocumentSpec, NodeSpec } from "../src/spec.js";
import {
  assertFiniteDocumentSpec,
  formatMapKey,
  normalizeAxisLimitsSpec,
  normalizeBandSpan,
  normalizeBarSeries,
  normalizeChartMark,
  normalizeChartSpec,
  normalizeFiniteF64,
  normalizeFiniteNumber,
  normalizeFootballFieldRange,
  normalizeFootballFieldSpec,
  normalizeGroupedBarsSpec,
  normalizeGroupedHorizontalBarsSpec,
  normalizeHorizontalBarsSpec,
  normalizeStackedTimelineBarsSpec,
  normalizeVarianceBridgeSpec,
  normalizeVarianceBridgeStep,
  serializeDocumentSpec,
} from "../src/validate.js";

function baseDoc(root?: NodeSpec): DocumentSpec {
  return {
    defaultPageSize: { width: 960, height: 540 },
    themes: {
      light: {
        colors: { ink: "#111827", bg: "#ffffff" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
          },
        },
        tableStyles: {
          basic: {
            cellPadding: { top: 4, right: 6, bottom: 4, left: 6 },
            textStyle: "body",
          },
        },
      },
    },
    defaultTheme: "light",
    pages: [{ type: "page", ...(root !== undefined ? { root } : {}) }],
  };
}

function expectInvalidValueAt(fn: () => unknown, expectedAstPath: string): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(INVALID_VALUE), got ${String(caught)}`);
  }
  expect(caught.name).toBe("F10Error");
  expect(caught.code).toBe("INVALID_VALUE");
  expect(caught.astPath).toBe(expectedAstPath);
  expect(Object.hasOwn(caught, "astPath")).toBe(true);
  expect(caught.message.length).toBeGreaterThan(0);
  return caught;
}

describe("formatMapKey", () => {
  it("matches f10-core format_map_key escaping for quotes, backslashes, and control chars", () => {
    expect(formatMapKey("themes", "light")).toBe('themes["light"]');
    expect(formatMapKey("themes", 'a"b')).toBe('themes["a\\"b"]');
    expect(formatMapKey("themes", "a\\b")).toBe('themes["a\\\\b"]');
    expect(formatMapKey("themes", "a\nb\rc\td")).toBe('themes["a\\nb\\rc\\td"]');
    expect(formatMapKey("themes", "\u0000\u0007\u001f\u007f\u0080\u009f")).toBe(
      'themes["\\u0000\\u0007\\u001f\\u007f\\u0080\\u009f"]',
    );
    expect(formatMapKey("themes", "日本語😀")).toBe('themes["日本語😀"]');
  });
});

describe("normalizeFiniteNumber", () => {
  it("normalizes -0 to +0 and preserves exact finite f32 decimals", () => {
    const normalizedZero = normalizeFiniteNumber(-0, "x");
    expect(Object.is(normalizedZero, 0)).toBe(true);
    expect(Object.is(normalizedZero, -0)).toBe(false);
    expect(normalizeFiniteNumber(595.28, "defaultPageSize.width")).toBe(595.28);
    expect(normalizeFiniteNumber(3.4028234663852886e38, "max")).toBe(3.4028234663852886e38);
  });

  it("rejects NaN, ±Infinity, and f32-overflowing numbers with F10Error INVALID_VALUE", () => {
    for (const bad of [
      Number.NaN,
      Number.POSITIVE_INFINITY,
      Number.NEGATIVE_INFINITY,
      1e39,
      -1e39,
    ]) {
      expectInvalidValueAt(
        () => normalizeFiniteNumber(bad, "pages[0].root.width"),
        "pages[0].root.width",
      );
    }

    let caughtWithoutPath: unknown;
    try {
      normalizeFiniteNumber(Number.NaN);
    } catch (err) {
      caughtWithoutPath = err;
    }
    expect(caughtWithoutPath).toBeInstanceOf(F10Error);
    if (isF10Error(caughtWithoutPath)) {
      expect(caughtWithoutPath.code).toBe("INVALID_VALUE");
      expect(Object.hasOwn(caughtWithoutPath, "astPath")).toBe(false);
    }
  });
});

describe("assertFiniteDocumentSpec & serializeDocumentSpec", () => {
  it("normalizes -0 to +0 immutably across the whole document tree", () => {
    const raw: DocumentSpec = {
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        light: {
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: {
              fontRole: "sans",
              size: 10,
              weight: 400,
              leading: 14,
              letterSpacing: -0,
              color: "ink",
            },
          },
          tableStyles: {
            basic: {
              cellPadding: { top: -0, right: 4, bottom: -0, left: 4 },
              textStyle: "body",
              bottomRule: { type: "double", weight: 1, gap: -0, color: "ink" },
            },
          },
        },
      },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "box",
            padding: { top: -0, right: -0, bottom: -0, left: -0 },
            radius: -0,
            child: {
              type: "stack",
              gap: -0,
              children: [
                {
                  size: { type: "auto" },
                  node: {
                    type: "text",
                    textStyle: "body",
                    runs: [
                      {
                        type: "span",
                        style: { letterSpacing: -0 },
                        runs: [{ type: "text", text: "zero" }],
                      },
                    ],
                  },
                },
              ],
            },
          },
        },
      ],
    };

    const clean = assertFiniteDocumentSpec(raw);
    expect(clean).not.toBe(raw);
    // Input must remain untouched.
    expect(Object.is(raw.themes.light?.textStyles.body?.letterSpacing, -0)).toBe(true);
    // Output must normalize every -0 to +0.
    expect(Object.is(clean.themes.light?.textStyles.body?.letterSpacing, 0)).toBe(true);
    expect(Object.is(clean.themes.light?.tableStyles.basic?.cellPadding.top, 0)).toBe(true);
    const bottomRule = clean.themes.light?.tableStyles.basic?.bottomRule;
    expect(bottomRule?.type).toBe("double");
    if (bottomRule?.type === "double") {
      expect(Object.is(bottomRule.gap, 0)).toBe(true);
    }

    const root = clean.pages[0]?.root;
    expect(root?.type).toBe("box");
    if (root?.type === "box") {
      expect(Object.is(root.radius, 0)).toBe(true);
      expect(Object.is(root.padding?.top, 0)).toBe(true);
    }

    const json = serializeDocumentSpec(raw);
    expect(JSON.parse(json)).toEqual(clean);
  });

  it("reports exact 0-based astPath for nested theme, table, list, grid, layer, gradient, and span violations", () => {
    // 1. Escaped theme key + textStyle
    const badThemeDoc: DocumentSpec = {
      ...baseDoc(),
      themes: {
        'a"b': {
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: {
              fontRole: "sans",
              size: Number.NaN,
              weight: 400,
              leading: 14,
              color: "ink",
            },
          },
          tableStyles: {},
        },
      },
      defaultTheme: 'a"b',
    };
    expectInvalidValueAt(
      () => serializeDocumentSpec(badThemeDoc),
      'themes["a\\"b"].textStyles["body"].size',
    );

    // 2. Theme tableStyle border double gap
    const badTableStyleDoc: DocumentSpec = {
      ...baseDoc(),
      themes: {
        light: {
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {
            fin: {
              cellPadding: { top: 2, right: 4, bottom: 2, left: 4 },
              textStyle: "body",
              totalBottom: { type: "double", weight: 1, gap: 1e39, color: "ink" },
            },
          },
        },
      },
    };
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badTableStyleDoc),
      'themes["light"].tableStyles["fin"].totalBottom.gap',
    );

    // 3. Page gradient stop offset
    const badPageGradient: DocumentSpec = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          fill: {
            type: "linearGradient",
            start: { x: 0, y: 0 },
            end: { x: 1, y: 1 },
            stops: [
              { offset: 0, color: "bg" },
              { offset: Number.POSITIVE_INFINITY, color: "ink" },
            ],
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => serializeDocumentSpec(badPageGradient),
      "pages[0].fill.stops[1].offset",
    );

    // 4. Stack child box padding
    const badStackBox = baseDoc({
      type: "stack",
      children: [
        { node: { type: "box" } },
        {
          node: {
            type: "box",
            padding: { top: Number.NEGATIVE_INFINITY, right: 0, bottom: 0, left: 0 },
          },
        },
      ],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badStackBox),
      "pages[0].root.children[1].node.padding.top",
    );

    // 5. Grid track & grid item span
    const badGridTrack = baseDoc({
      type: "grid",
      columns: [{ type: "fr", weight: 1e39 }],
      children: [],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badGridTrack),
      "pages[0].root.columns[0].weight",
    );

    const badGridItem = baseDoc({
      type: "grid",
      columns: [{ type: "pt", value: 100 }],
      children: [{ col: 0, row: 0, colSpan: Number.NaN, node: { type: "box" } }],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badGridItem),
      "pages[0].root.children[0].colSpan",
    );

    // 6. Layer inset
    const badLayer = baseDoc({
      type: "layer",
      children: [
        {
          inset: { top: 0, right: 0, bottom: Number.POSITIVE_INFINITY, left: 0 },
          node: { type: "box" },
        },
      ],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badLayer),
      "pages[0].root.children[0].inset.bottom",
    );

    // 7. Nested list item inline span style
    const badListSpan = baseDoc({
      type: "list",
      textStyle: "body",
      marker: { type: "dash", width: 6, thickness: 1 },
      indent: 12,
      subIndent: 12,
      items: [
        {
          runs: [{ type: "text", text: "Parent" }],
          children: [
            {
              runs: [
                {
                  type: "span",
                  style: { letterSpacing: Number.NaN },
                  runs: [{ type: "text", text: "Child" }],
                },
              ],
            },
          ],
        },
      ],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badListSpan),
      "pages[0].root.items[0].children[0].runs[0].style.letterSpacing",
    );

    // 8. Table cell gradient & indent
    const badTableCell = baseDoc({
      type: "table",
      tableStyle: "basic",
      columns: [{ width: { type: "auto" } }],
      rows: [
        {
          cells: [
            {
              indent: 4,
              fill: {
                type: "linearGradient",
                start: { x: 0, y: 0 },
                end: { x: 1e39, y: 1 },
                stops: [
                  { offset: 0, color: "bg" },
                  { offset: 1, color: "ink" },
                ],
              },
              runs: [{ type: "text", text: "Cell" }],
            },
          ],
        },
      ],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badTableCell),
      "pages[0].root.rows[0].cells[0].fill.end.x",
    );

    // 9. Rule weight & box stroke side weight
    const badRule = baseDoc({
      type: "rule",
      direction: "horizontal",
      weight: Number.NaN,
      color: "ink",
    });
    expectInvalidValueAt(() => assertFiniteDocumentSpec(badRule), "pages[0].root.weight");

    const badStroke = baseDoc({
      type: "box",
      stroke: { right: { weight: Number.POSITIVE_INFINITY, color: "ink" } },
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badStroke),
      "pages[0].root.stroke.right.weight",
    );
  });

  it("preserves unknown own properties, validates their finiteness, normalizes -0, and rejects cycles", () => {
    const docWithUnknowns: DocumentSpec = baseDoc({ type: "box" });
    Object.defineProperty(docWithUnknowns, "extraTop", {
      value: true,
      enumerable: true,
      writable: true,
      configurable: true,
    });
    const lightTheme = docWithUnknowns.themes.light;
    if (lightTheme !== undefined) {
      Object.defineProperty(lightTheme, "themeExtra", {
        value: { nestedZero: -0 },
        enumerable: true,
        writable: true,
        configurable: true,
      });
      const bodyStyle = lightTheme.textStyles.body;
      if (bodyStyle !== undefined) {
        Object.defineProperty(bodyStyle, "uppercase", {
          value: true,
          enumerable: true,
          writable: true,
          configurable: true,
        });
      }
    }
    const rootNode = docWithUnknowns.pages[0]?.root;
    if (rootNode !== undefined) {
      Object.defineProperty(rootNode, "margin", {
        value: 16,
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }

    const normalized = assertFiniteDocumentSpec(docWithUnknowns);
    const parsed: unknown = JSON.parse(serializeDocumentSpec(docWithUnknowns));
    expect(parsed).toMatchObject({
      extraTop: true,
      themes: {
        light: {
          themeExtra: { nestedZero: 0 },
          textStyles: {
            body: { uppercase: true },
          },
        },
      },
      pages: [
        {
          type: "page",
          root: { type: "box", margin: 16 },
        },
      ],
    });
    const normalizedThemeExtra: unknown = Reflect.get(normalized.themes.light ?? {}, "themeExtra");
    if (typeof normalizedThemeExtra === "object" && normalizedThemeExtra !== null) {
      expect(Object.is(Reflect.get(normalizedThemeExtra, "nestedZero"), 0)).toBe(true);
    }

    // Non-finite numbers inside unknown fields must be rejected with exact astPath.
    const docWithNaNUnknown = baseDoc({ type: "box" });
    if (docWithNaNUnknown.pages[0]?.root !== undefined) {
      Object.defineProperty(docWithNaNUnknown.pages[0].root, "extra", {
        value: { items: [1, Number.NaN] },
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }
    expectInvalidValueAt(
      () => serializeDocumentSpec(docWithNaNUnknown),
      "pages[0].root.extra.items[1]",
    );

    const docWithEscapedUnknownKey = baseDoc({ type: "box" });
    if (docWithEscapedUnknownKey.pages[0]?.root !== undefined) {
      Object.defineProperty(docWithEscapedUnknownKey.pages[0].root, 'bad"key', {
        value: 1e39,
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }
    expectInvalidValueAt(
      () => serializeDocumentSpec(docWithEscapedUnknownKey),
      'pages[0].root["bad\\"key"]',
    );

    const docWithTopInfinity = baseDoc({ type: "box" });
    Object.defineProperty(docWithTopInfinity, "extraTop", {
      value: Number.POSITIVE_INFINITY,
      enumerable: true,
      writable: true,
      configurable: true,
    });
    expectInvalidValueAt(() => serializeDocumentSpec(docWithTopInfinity), "extraTop");

    // Cyclic references (known and unknown) must throw F10Error("INVALID_VALUE") cleanly.
    const cyclicBox: { type: "box"; child?: NodeSpec } = { type: "box" };
    cyclicBox.child = cyclicBox;
    expectInvalidValueAt(() => assertFiniteDocumentSpec(baseDoc(cyclicBox)), "pages[0].root.child");

    const cyclicUnknown: Record<string, unknown> = {};
    cyclicUnknown.self = cyclicUnknown;
    const docWithCyclicUnknown = baseDoc({ type: "box" });
    if (docWithCyclicUnknown.pages[0]?.root !== undefined) {
      Object.defineProperty(docWithCyclicUnknown.pages[0].root, "extra", {
        value: cyclicUnknown,
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(docWithCyclicUnknown),
      "pages[0].root.extra.self",
    );
  });

  it("passes unknown schema variants/nulls through for f10-core while checking finiteness, -0, bigint, and cycles everywhere", () => {
    const futureChartDoc = {
      ...baseDoc(),
      pages: [
        { type: "page", root: { type: "chart", values: [1, -0, 2] } },
        { type: "flowSection", metadata: null },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [futureChartDoc]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(JSON.parse(serialized)).toMatchObject({
        pages: [
          { type: "page", root: { type: "chart", values: [1, 0, 2] } },
          { type: "flowSection", metadata: null },
        ],
      });
    }

    const badChartNumber = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", values: [1, Number.NaN] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badChartNumber]),
      "pages[0].root.values[1]",
    );

    const badKeywordsNaN = {
      ...baseDoc(),
      metadata: { title: "Deck", keywords: ["ok", Number.NaN] },
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badKeywordsNaN]),
      "metadata.keywords[1]",
    );

    const cyclicKeywords: unknown[] = ["ok"];
    cyclicKeywords.push(cyclicKeywords);
    const badKeywordsCycle = {
      ...baseDoc(),
      metadata: { title: "Deck", keywords: cyclicKeywords },
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badKeywordsCycle]),
      "metadata.keywords[1]",
    );

    const badBigIntDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", width: 10n } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badBigIntDoc]),
      "pages[0].root.width",
    );

    // Reject non-JSON function/symbol values (including own toJSON hooks that could emit NaN/Infinity).
    const badToJsonDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "box",
            extra: {
              toJSON: () => ({ width: Number.NaN, height: Number.POSITIVE_INFINITY }),
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badToJsonDoc]),
      "pages[0].root.extra.toJSON",
    );

    const badFnArrayDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: [1, () => 42] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [badFnArrayDoc]),
      "pages[0].root.extra[1]",
    );

    const badSymbolDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: Symbol("x") } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [badSymbolDoc]),
      "pages[0].root.extra",
    );

    const badSymbolArrayDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: [Symbol("a")] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [badSymbolArrayDoc]),
      "pages[0].root.extra[0]",
    );
  });

  it("preserves BoxSpec stroke-before-radius key order and clones shared non-cyclic DAG nodes", () => {
    const sharedPadding = { top: 4, right: 8, bottom: 4, left: 8 };
    const sharedLeaf: NodeSpec = {
      type: "text",
      textStyle: "body",
      runs: [{ type: "text", text: "shared" }],
    };
    const doc = baseDoc({
      type: "stack",
      children: [
        {
          node: {
            type: "box",
            padding: sharedPadding,
            fill: { type: "solid", color: "bg" },
            stroke: { top: { weight: 1, color: "ink" } },
            radius: 4,
            child: sharedLeaf,
          },
        },
        {
          node: {
            type: "box",
            padding: sharedPadding,
            child: sharedLeaf,
          },
        },
      ],
    });

    const normalized = assertFiniteDocumentSpec(doc);
    const root = normalized.pages[0]?.root;
    expect(root?.type).toBe("stack");
    if (root?.type === "stack") {
      const firstBox = root.children[0]?.node;
      const secondBox = root.children[1]?.node;
      expect(firstBox?.type).toBe("box");
      expect(secondBox?.type).toBe("box");
      if (firstBox?.type === "box" && secondBox?.type === "box") {
        expect(Object.keys(firstBox)).toEqual([
          "type",
          "padding",
          "fill",
          "stroke",
          "radius",
          "child",
        ]);
        expect(firstBox.padding).not.toBe(secondBox.padding);
        expect(firstBox.child).not.toBe(secondBox.child);
      }
    }
  });

  it("rejects non-object top-level document inputs as F10Error INVALID_VALUE without astPath", () => {
    for (const invalidRoot of [null, undefined, [], "not-a-doc", 42]) {
      let caughtRoot: unknown;
      try {
        Reflect.apply(assertFiniteDocumentSpec, undefined, [invalidRoot]);
      } catch (err) {
        caughtRoot = err;
      }
      expect(caughtRoot).toBeInstanceOf(F10Error);
      if (isF10Error(caughtRoot)) {
        expect(caughtRoot.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caughtRoot, "astPath")).toBe(false);
      }
    }
  });

  it("preserves JSON.parse __proto__ keys without mutating prototypes across themes, maps, and unknown objects", () => {
    const parsedDoc: unknown = JSON.parse(
      JSON.stringify({
        defaultPageSize: { width: 960, height: 540 },
        themes: {},
        defaultTheme: "__proto__",
        pages: [{ type: "page", root: { type: "box" } }],
      })
        .replace(
          '"themes":{}',
          '"themes":{"__proto__":{"colors":{"__proto__":"#111827"},"fonts":{"__proto__":["Instrument Sans"]},"textStyles":{"__proto__":{"fontRole":"__proto__","size":10,"weight":400,"leading":14,"color":"__proto__"}},"tableStyles":{"__proto__":{"cellPadding":{"top":4,"right":6,"bottom":4,"left":6},"textStyle":"__proto__"}}}}',
        )
        .replace(
          '"root":{"type":"box"}',
          '"root":{"type":"box","extra":{"__proto__":{"flag":true,"zero":-0}}}',
        ),
    );

    const normalized: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [parsedDoc]);
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [parsedDoc]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain('"themes":{"__proto__":');
      expect(serialized).toContain('"colors":{"__proto__":"#111827"}');
      expect(serialized).toContain('"fonts":{"__proto__":["Instrument Sans"]}');
      expect(serialized).toContain('"textStyles":{"__proto__":');
      expect(serialized).toContain('"tableStyles":{"__proto__":');
      expect(serialized).toContain('"extra":{"__proto__":{"flag":true,"zero":0}}');
    }

    expect(typeof normalized).toBe("object");
    if (typeof normalized === "object" && normalized !== null) {
      const themesObj: unknown = Reflect.get(normalized, "themes");
      expect(typeof themesObj).toBe("object");
      if (typeof themesObj === "object" && themesObj !== null) {
        expect(Object.getPrototypeOf(themesObj)).toBe(Object.prototype);
        expect(Object.hasOwn(themesObj, "__proto__")).toBe(true);
        const protoTheme: unknown = Object.getOwnPropertyDescriptor(themesObj, "__proto__")?.value;
        expect(typeof protoTheme).toBe("object");
        if (typeof protoTheme === "object" && protoTheme !== null) {
          for (const mapKey of ["colors", "fonts", "textStyles", "tableStyles"]) {
            const subMap: unknown = Reflect.get(protoTheme, mapKey);
            expect(typeof subMap).toBe("object");
            if (typeof subMap === "object" && subMap !== null) {
              expect(Object.getPrototypeOf(subMap)).toBe(Object.prototype);
              expect(Object.hasOwn(subMap, "__proto__")).toBe(true);
            }
          }
        }

        // Also verify builders.document() preserves __proto__ theme keys safely.
        const builtDoc: unknown = Reflect.apply(document, undefined, [
          {
            defaultPageSize: pageSize("16:9"),
            themes: themesObj,
            defaultTheme: "__proto__",
            pages: [page()],
          },
        ]);
        if (typeof builtDoc === "object" && builtDoc !== null) {
          const builtThemes: unknown = Reflect.get(builtDoc, "themes");
          if (typeof builtThemes === "object" && builtThemes !== null) {
            expect(Object.getPrototypeOf(builtThemes)).toBe(Object.prototype);
            expect(Object.hasOwn(builtThemes, "__proto__")).toBe(true);
          }
        }
      }

      const pagesObj: unknown = Reflect.get(normalized, "pages");
      if (Array.isArray(pagesObj)) {
        const firstPage: unknown = pagesObj[0];
        if (typeof firstPage === "object" && firstPage !== null) {
          const rootObj: unknown = Reflect.get(firstPage, "root");
          if (typeof rootObj === "object" && rootObj !== null) {
            const extraObj: unknown = Reflect.get(rootObj, "extra");
            if (typeof extraObj === "object" && extraObj !== null) {
              expect(Object.getPrototypeOf(extraObj)).toBe(Object.prototype);
              expect(Object.hasOwn(extraObj, "__proto__")).toBe(true);
            }
          }
        }
      }
    }
  });

  it("skips undefined own entries in theme colors and fonts maps during normalization", () => {
    const doc = baseDoc();
    const light = doc.themes.light;
    if (light !== undefined) {
      Object.defineProperty(light.colors, "ghost", {
        value: undefined,
        enumerable: true,
        writable: true,
        configurable: true,
      });
      Object.defineProperty(light.fonts, "ghost", {
        value: undefined,
        enumerable: true,
        writable: true,
        configurable: true,
      });
    }

    const normalized = assertFiniteDocumentSpec(doc);
    expect(Object.hasOwn(normalized.themes.light?.colors ?? {}, "ghost")).toBe(false);
    expect(Object.hasOwn(normalized.themes.light?.fonts ?? {}, "ghost")).toBe(false);
    expect(normalized.themes.light?.colors.ink).toBe("#111827");
    expect(normalized.themes.light?.fonts.sans).toEqual(["Instrument Sans"]);
  });
});

describe("Scenario 4: Field-aware f64 finiteness and chart sub-spec normalizers", () => {
  it("normalizes finite f64 values including > f32::MAX and -0, and rejects NaN/±Infinity", () => {
    const zero = normalizeFiniteF64(-0, "spec.values[0]");
    expect(Object.is(zero, 0)).toBe(true);
    expect(Object.is(zero, -0)).toBe(false);
    expect(normalizeFiniteF64(1e39, "v")).toBe(1e39);
    expect(normalizeFiniteF64(1e100, "v")).toBe(1e100);
    expect(normalizeFiniteF64(-1e100, "v")).toBe(-1e100);
    expect(normalizeFiniteF64(Number.MAX_VALUE, "v")).toBe(Number.MAX_VALUE);
    expect(normalizeFiniteF64(-Number.MAX_VALUE, "v")).toBe(-Number.MAX_VALUE);

    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expectInvalidValueAt(() => normalizeFiniteF64(bad, "spec.values[2]"), "spec.values[2]");
    }

    let caughtNoPath: unknown;
    try {
      normalizeFiniteF64(Number.POSITIVE_INFINITY);
    } catch (err) {
      caughtNoPath = err;
    }
    expect(caughtNoPath).toBeInstanceOf(F10Error);
    if (isF10Error(caughtNoPath)) {
      expect(caughtNoPath.code).toBe("INVALID_VALUE");
      expect(Object.hasOwn(caughtNoPath, "astPath")).toBe(false);
    }
  });

  it("accepts f64 values > f32::MAX, normalizes -0, and preserves null on canonical chart fields across root and all 5 containers", () => {
    const barsChart: NodeSpec = {
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["A", "B", "C"],
        values: [-1e100, -0, 1e100],
        yLim: { min: -2e100, max: 2e100 },
        marks: [
          { type: "referenceLine", value: 1.5e100, label: "Cap" },
          { type: "callout", categoryIndex: 2, value: -0, text: "Zero" },
        ],
      },
    };

    const linesChart: NodeSpec = {
      type: "chart",
      spec: {
        type: "multiScenarioLines",
        categories: ["Q1", "Q2", "Q3"],
        series: [
          { name: "Base", values: [1e100, null, -0] },
          { name: "Downside", values: [null, -1e100, 5e99] },
        ],
        yLim: { min: -1.5e100, max: 1.5e100 },
        marks: [
          { type: "referenceLine", value: -0 },
          { type: "callout", categoryIndex: 1, value: -1e100, text: "Trough" },
        ],
      },
    };

    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        // 1. Page root
        { type: "page", root: barsChart },
        // 2. Nested inside box -> stack -> row -> grid -> layer
        {
          type: "page",
          root: {
            type: "box",
            child: {
              type: "stack",
              children: [
                {
                  node: {
                    type: "row",
                    children: [
                      {
                        node: {
                          type: "grid",
                          columns: [{ type: "fr", weight: 1 }],
                          children: [
                            {
                              node: {
                                type: "layer",
                                children: [{ node: linesChart }, { node: barsChart }],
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
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    const parsed: unknown = JSON.parse(serializeDocumentSpec(doc));
    expect(parsed).toEqual(normalized);

    const rootChart = normalized.pages[0]?.root;
    expect(rootChart?.type).toBe("chart");
    if (rootChart?.type === "chart" && rootChart.spec.type === "timelineBars") {
      expect(rootChart.spec.values).toEqual([-1e100, 0, 1e100]);
      expect(Object.is(rootChart.spec.values[1], 0)).toBe(true);
      expect(rootChart.spec.yLim).toEqual({ min: -2e100, max: 2e100 });
      const m0 = rootChart.spec.marks?.[0];
      const m1 = rootChart.spec.marks?.[1];
      expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1.5e100);
      expect(Object.is(m1?.type === "callout" ? m1.value : undefined, 0)).toBe(true);
    }

    // Check deeply nested multiScenarioLines preserves sparse null and normalizes -0 -> +0.
    const page2Root = normalized.pages[1]?.root;
    expect(page2Root?.type).toBe("box");
    if (
      page2Root?.type === "box" &&
      page2Root.child?.type === "stack" &&
      page2Root.child.children[0]?.node.type === "row" &&
      page2Root.child.children[0].node.children[0]?.node.type === "grid" &&
      page2Root.child.children[0].node.children[0].node.children[0]?.node.type === "layer"
    ) {
      const nestedLines =
        page2Root.child.children[0].node.children[0].node.children[0].node.children[0]?.node;
      expect(nestedLines?.type).toBe("chart");
      if (nestedLines?.type === "chart" && nestedLines.spec.type === "multiScenarioLines") {
        expect(nestedLines.spec.series[0]?.values).toEqual([1e100, null, 0]);
        expect(Object.is(nestedLines.spec.series[0]?.values[2], 0)).toBe(true);
        expect(nestedLines.spec.series[1]?.values).toEqual([null, -1e100, 5e99]);
        const lm0 = nestedLines.spec.marks?.[0];
        const lm1 = nestedLines.spec.marks?.[1];
        expect(Object.is(lm0?.type === "referenceLine" ? lm0.value : undefined, 0)).toBe(true);
        expect(lm1?.type === "callout" ? lm1.value : undefined).toBe(-1e100);
      }
    }

    // Order-independence: `values` appearing before `type` on ChartSpec still uses f64.
    const valuesFirstChart = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              values: [1e100],
              categories: ["A"],
              type: "timelineBars",
            },
          },
        },
      ],
    };
    const serializedOrderIndependent: unknown = Reflect.apply(serializeDocumentSpec, undefined, [
      valuesFirstChart,
    ]);
    expect(typeof serializedOrderIndependent).toBe("string");
    if (typeof serializedOrderIndependent === "string") {
      expect(JSON.parse(serializedOrderIndependent)).toMatchObject({
        pages: [{ root: { spec: { values: [1e100] } } }],
      });
    }
  });

  it("rejects NaN/±Infinity on chart f64 fields with exact 0-based astPath", () => {
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [1, Number.NaN],
            },
          }),
        ),
      "pages[0].root.spec.values[1]",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "box",
            child: {
              type: "chart",
              spec: {
                type: "multiScenarioLines",
                categories: ["A", "B"],
                series: [{ name: "S", values: [null, Number.POSITIVE_INFINITY] }],
              },
            },
          }),
        ),
      "pages[0].root.child.spec.series[0].values[1]",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              yLim: { min: 0, max: Number.NEGATIVE_INFINITY },
            },
          }),
        ),
      "pages[0].root.spec.yLim.max",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "referenceLine", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );

    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              marks: [
                { type: "callout", categoryIndex: 0, value: Number.POSITIVE_INFINITY, text: "x" },
              ],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );
  });

  it("still enforces f32 range on Theme.chart, integer chart metadata, unknown marks, and non-chart fields named values/yLim/value", () => {
    // Theme.chart numeric field -> f32
    const badChartThemeDoc: DocumentSpec = {
      ...baseDoc(),
      themes: {
        light: {
          colors: { ink: "#111827", bg: "#ffffff" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
          chart: {
            fontRole: "sans",
            series: ["ink"],
            actualColor: "ink",
            forecastColor: "ink",
            positiveColor: "ink",
            negativeColor: "ink",
            mutedBarColor: "ink",
            axisColor: "ink",
            gridColor: "ink",
            labelColor: "ink",
            mutedLabelColor: "ink",
            forecastZoneFill: "bg",
            legendCardFill: "bg",
            legendCardBorder: "ink",
            calloutFill: "bg",
            referenceLineColor: "ink",
            markerHaloColor: "bg",
            compactThresholds: { narrowWidth: 260, shortHeight: 150 },
            minPlotSize: { width: 1e39, height: 50 },
            typography: {
              regular: { tickSize: 8, axisLabelSize: 8, valueSize: 8, legendSize: 8 },
              compact: { tickSize: 7, axisLabelSize: 7, valueSize: 7, legendSize: 7 },
            },
          },
        },
      },
    };
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(badChartThemeDoc),
      'themes["light"].chart.minPlotSize.width',
    );

    // Chart integer metadata fields (`forecastStart`, `legendNcol`, `categoryIndex`) -> f32
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              forecastStart: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.forecastStart",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["A"],
              series: [{ name: "S", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "callout", categoryIndex: 1e39, value: 1e100, text: "hi" }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // Unknown mark type `value` -> f32
    const unknownMarkDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", value: 1e39 }],
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownMarkDoc]),
      "pages[0].root.spec.marks[0].value",
    );

    // Non-chart objects with `values`, `yLim`, or `value` remain f32-checked.
    const boxWithValues = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", values: [1e39] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithValues]),
      "pages[0].root.values[0]",
    );

    const boxWithYLim = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", yLim: { min: 1e39, max: 2e39 } } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithYLim]),
      "pages[0].root.yLim.min",
    );

    const boxWithValue = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", value: 1e39 } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [boxWithValue]),
      "pages[0].root.value",
    );

    const gridPtTrack = baseDoc({
      type: "grid",
      columns: [{ type: "pt", value: 1e39 }],
      children: [],
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(gridPtTrack),
      "pages[0].root.columns[0].value",
    );

    // Direct `values` directly on ChartNodeSpec (outside `spec`) stays f32-checked.
    const chartDirectValues = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", values: [1e39] } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [chartDirectValues]),
      "pages[0].root.values[0]",
    );
  });

  it("preserves unknown own properties and __proto__ keys inside chart specs without prototype mutation", () => {
    const rawJson = JSON.stringify({
      defaultPageSize: { width: 960, height: 540 },
      themes: {
        light: {
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {},
        },
      },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["FY24"],
              values: [1e100],
              extraChartField: true,
              marks: [{ type: "referenceLine", value: -1e100, extraMarkField: 1 }],
            },
          },
        },
      ],
    }).replace('"extraChartField":true', '"extraChartField":true,"__proto__":{"chartProto":true}');

    const parsedDoc: unknown = JSON.parse(rawJson);
    const normalized: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [parsedDoc]);
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [parsedDoc]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain('"extraChartField":true');
      expect(serialized).toContain('"__proto__":{"chartProto":true}');
      expect(serialized).toContain('"extraMarkField":1');
    }

    if (typeof normalized === "object" && normalized !== null) {
      const pages: unknown = Reflect.get(normalized, "pages");
      if (Array.isArray(pages) && typeof pages[0] === "object" && pages[0] !== null) {
        const root: unknown = Reflect.get(pages[0], "root");
        if (typeof root === "object" && root !== null) {
          const specObj: unknown = Reflect.get(root, "spec");
          if (typeof specObj === "object" && specObj !== null) {
            expect(Object.getPrototypeOf(specObj)).toBe(Object.prototype);
            expect(Object.hasOwn(specObj, "__proto__")).toBe(true);
          }
        }
      }
    }
  });

  it("validates focused chart normalizers for tuples, canonical yLim, tags, cycles, sparse holes, and empty marks omission", () => {
    expect(normalizeAxisLimitsInput([-0, 1e100], "yLim")).toEqual({ min: 0, max: 1e100 });
    expect(Object.is(normalizeAxisLimitsInput([-0, 10], "yLim").min, 0)).toBe(true);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeAxisLimitsInput, undefined, [[0], "yLim"]),
      "yLim",
    );
    expectInvalidValueAt(() => normalizeAxisLimitsInput([Number.NaN, 10], "yLim"), "yLim.min");

    // Canonical normalizers reject raw tuple shorthand.
    expectInvalidValueAt(
      () => Reflect.apply(normalizeAxisLimitsSpec, undefined, [[0, 10], "yLim"]),
      "yLim",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["A"], values: [1], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );

    expect(
      normalizeChartMark({ type: "referenceLine", value: -0, label: "Target" }, "marks[0]"),
    ).toEqual({ type: "referenceLine", value: 0, label: "Target" });
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartMark, undefined, [{ type: "sparkline", value: 1 }, "marks[0]"]),
      "marks[0].type",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [{ type: "band", value: 1 }, "marks[0]"]),
      "marks[0].span",
    );

    const normalizedBars = normalizeChartSpec(
      {
        type: "timelineBars",
        categories: ["A"],
        values: [1e100],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(normalizedBars, "marks")).toBe(false);

    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [{ type: "pie" }, "spec"]),
      "spec.type",
    );

    // Genuine self-referential cycles trigger the `seen` cycle guard directly.
    const cyclicLines: {
      type: "multiScenarioLines";
      categories: string[];
      series: unknown[];
    } = {
      type: "multiScenarioLines",
      categories: ["A"],
      series: [],
    };
    cyclicLines.series.push(cyclicLines);
    const seriesCycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicLines, "spec"]),
      "spec.series[0]",
    );
    expect(seriesCycleErr.message).toMatch(/cyclic reference/);

    const cyclicBars: {
      type: "timelineBars";
      categories: string[];
      values: number[];
      yLim?: unknown;
    } = {
      type: "timelineBars",
      categories: ["A"],
      values: [1],
    };
    cyclicBars.yLim = cyclicBars;
    const yLimCycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicBars, "spec"]),
      "spec.yLim",
    );
    expect(yLimCycleErr.message).toMatch(/cyclic reference/);

    // Sparse-array holes are rejected instead of skipped or coerced to `null`.
    const sparseNums: number[] = [];
    sparseNums[0] = 10;
    sparseNums[2] = 30;
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          { type: "timelineBars", categories: ["A", "B", "C"], values: sparseNums },
          "spec",
        ),
      "spec.values[1]",
    );
    expectInvalidValueAt(
      () =>
        normalizeChartSpec(
          {
            type: "multiScenarioLines",
            categories: ["A", "B", "C"],
            series: [{ name: "S", values: sparseNums }],
          },
          "spec",
        ),
      "spec.series[0].values[1]",
    );

    const sparseMarks: unknown[] = [];
    sparseMarks[0] = { type: "referenceLine", value: 10 };
    sparseMarks[2] = { type: "referenceLine", value: 20 };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "timelineBars", categories: ["A"], values: [1], marks: sparseMarks },
          "spec",
        ]),
      "spec.marks[1]",
    );

    const sparseSeries: unknown[] = [];
    sparseSeries[0] = { name: "S", values: [1] };
    sparseSeries[2] = { name: "T", values: [2] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeChartSpec, undefined, [
          { type: "multiScenarioLines", categories: ["A"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[1]",
    );
  });

  it("snapshots getter-defined type properties once in cloneFiniteRecord instead of re-invoking per key", () => {
    let nodeTypeReads = 0;
    let specTypeReads = 0;
    let markTypeReads = 0;

    const markWithGetter = {
      get type(): "referenceLine" {
        markTypeReads += 1;
        return "referenceLine";
      },
      value: 1e100,
      label: "Cap",
    };

    const specWithGetter = {
      get type(): "timelineBars" {
        specTypeReads += 1;
        return "timelineBars";
      },
      categories: ["FY24"],
      values: [2e100],
      yLim: { min: 0, max: 3e100 },
      marks: [markWithGetter],
    };

    const chartWithGetter: NodeSpec = {
      get type(): "chart" {
        nodeTypeReads += 1;
        return "chart";
      },
      label: "getter-chart",
      spec: specWithGetter,
    };

    const normalized = assertFiniteDocumentSpec(baseDoc(chartWithGetter));
    expect(nodeTypeReads).toBe(1);
    expect(specTypeReads).toBe(1);
    expect(markTypeReads).toBe(1);

    const root = normalized.pages[0]?.root;
    expect(root?.type).toBe("chart");
    if (root?.type === "chart" && root.spec.type === "timelineBars") {
      expect(root.spec.values).toEqual([2e100]);
      expect(root.spec.yLim).toEqual({ min: 0, max: 3e100 });
      const m0 = root.spec.marks?.[0];
      expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1e100);
    }
  });

  it("normalizes stackedTimelineBars f64 series/yLim/marks, rejects non-finite/sparse/null, and preserves unknown keys", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "stackedTimelineBars",
          categories: ["Q1", "Q2"],
          series: [
            { name: "A", values: [1e100, -0], color: "ink" },
            { name: "B", values: [-2e100, 3e100] },
          ],
          yLim: { min: -3e100, max: 4e100 },
          marks: [
            { type: "referenceLine", value: -0 },
            { type: "callout", categoryIndex: 1, value: 3e100, text: "Hi" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "stackedTimelineBars"
    ) {
      expect(root.child.spec.series[0]?.values).toEqual([1e100, 0]);
      expect(Object.is(root.child.spec.series[0]?.values[1], 0)).toBe(true);
      const m0 = root.child.spec.marks?.[0];
      expect(Object.is(m0?.type === "referenceLine" ? m0.value : undefined, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > stackedTimelineBars");
    }

    // Order-independent `series` before `type` still walks values as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "A", values: [1e100] }],
              categories: ["Q1"],
              type: "stackedTimelineBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1e+100");
    }

    // Non-finite f64 series value and f32 overflow on integer metadata.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1", "Q2"],
              series: [{ name: "A", values: [1, Number.NaN] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own properties pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1e100], extraSeriesKey: 7 }],
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSeriesKey":7');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizers: dense null, sparse holes, tuple yLim rejection, empty marks omission, cycles.
    expect(normalizeBarSeries({ name: "S", values: [-0, 1e100] }, "series[0]")).toEqual({
      name: "S",
      values: [0, 1e100],
    });
    expectInvalidValueAt(
      () => Reflect.apply(normalizeBarSeries, undefined, [{ name: "S", values: [null] }, "s"]),
      "s.values[0]",
    );
    const sparse: number[] = [];
    sparse[0] = 1;
    sparse[2] = 3;
    expectInvalidValueAt(
      () => normalizeBarSeries({ name: "S", values: sparse }, "s"),
      "s.values[1]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeStackedTimelineBarsSpec, undefined, [
          { categories: ["Q1"], series: [{ name: "S", values: [1] }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );
    const omittedMarks = normalizeChartSpec(
      {
        type: "stackedTimelineBars",
        categories: ["Q1"],
        series: [{ name: "S", values: [1] }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: {
      type: "stackedTimelineBars";
      categories: string[];
      series: unknown[];
    } = { type: "stackedTimelineBars", categories: ["Q1"], series: [] };
    cyclic.series.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes groupedBars f64 series/yLim/marks, rejects non-finite/sparse/null/undefined/non-array/cycles, and preserves unknown keys", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "groupedBars",
          categories: ["Q1", "Q2"],
          series: [
            { name: "A", values: [1e100, -0], color: "ink" },
            { name: "B", values: [-2e100, 3e100] },
          ],
          yLim: { min: -3e100, max: 4e100 },
          marks: [
            { type: "referenceLine", value: -0 },
            { type: "callout", categoryIndex: 1, value: 3e100, text: "Hi" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "groupedBars"
    ) {
      expect(root.child.spec.series[0]?.values).toEqual([1e100, 0]);
      expect(Object.is(root.child.spec.series[0]?.values[1], 0)).toBe(true);
      const m0 = root.child.spec.marks?.[0];
      expect(Object.is(m0?.type === "referenceLine" ? m0.value : undefined, 0)).toBe(true);
    } else {
      expect.unreachable("expected box > chart > groupedBars");
    }

    // Order-independent `series` before `type` still walks values as f64.
    const seriesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              series: [{ name: "A", values: [1e100] }],
              categories: ["Q1"],
              type: "groupedBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [seriesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1e+100");
    }

    // Non-finite f64 series values (NaN, ±Infinity) and f32 overflow on legendNcol.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1", "Q2"],
              series: [{ name: "A", values: [1, Number.NaN] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[1]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [Number.POSITIVE_INFINITY] }],
            },
          }),
        ),
      "pages[0].root.spec.series[0].values[0]",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1] }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );

    // Unknown own properties (including `forecastStart`) pass through serializeDocumentSpec for Rust deny_unknown_fields.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "groupedBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [1e100], extraSeriesKey: 7 }],
              forecastStart: 0,
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraSeriesKey":7');
      expect(unknownJson).toContain('"forecastStart":0');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizer: non-array, sparse series hole, null/undefined entry, tuple yLim, empty marks omission, cycles.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: "bad", series: [] },
          "spec",
        ]),
      "spec.categories",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: "bad" },
          "spec",
        ]),
      "spec.series",
    );
    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", values: [1] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [null] },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [undefined] },
          "spec",
        ]),
      "spec.series[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedBarsSpec, undefined, [
          { categories: ["Q1"], series: [{ name: "S", values: [1] }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );
    const omittedMarks = normalizeChartSpec(
      {
        type: "groupedBars",
        categories: ["Q1"],
        series: [{ name: "S", values: [1] }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: {
      type: "groupedBars";
      categories: string[];
      series: unknown[];
    } = { type: "groupedBars", categories: ["Q1"], series: [] };
    cyclic.series.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.series[0]",
    );
  });

  it("normalizes varianceBridge f64 steps/yLim/marks, rejects non-finite/sparse/null/undefined/non-array/cycles, and preserves unknown keys (C02 Scenario 9)", () => {
    const doc = baseDoc({
      type: "box",
      child: {
        type: "chart",
        spec: {
          type: "varianceBridge",
          steps: [
            { label: "Start", kind: "total", value: -0 },
            { label: "Up", kind: "delta", value: 1e100 },
            { label: "Down", kind: "delta", value: -5e99 },
          ],
          yLim: { min: -0, max: 2e100 },
          legendNcol: 2,
          marks: [
            { type: "referenceLine", value: 1.5e100 },
            { type: "callout", categoryIndex: 1, value: -0, text: "Zero" },
          ],
        },
      },
    });
    const normalized = assertFiniteDocumentSpec(doc);
    const rootBox = normalized.pages[0]?.root;
    expect(rootBox?.type).toBe("box");
    if (
      rootBox?.type === "box" &&
      rootBox.child?.type === "chart" &&
      rootBox.child.spec.type === "varianceBridge"
    ) {
      expect(Object.is(rootBox.child.spec.steps[0]?.value, 0)).toBe(true);
      expect(rootBox.child.spec.steps[1]?.value).toBe(1e100);
      expect(rootBox.child.spec.steps[2]?.value).toBe(-5e99);
      expect(rootBox.child.spec.yLim).toEqual({ min: 0, max: 2e100 });
      expect(Object.is(rootBox.child.spec.yLim?.min, 0)).toBe(true);
      const m0 = rootBox.child.spec.marks?.[0];
      const m1 = rootBox.child.spec.marks?.[1];
      expect(m0?.type === "referenceLine" ? m0.value : undefined).toBe(1.5e100);
      expect(Object.is(m1?.type === "callout" ? m1.value : undefined, 0)).toBe(true);
    }

    // `legendNcol` and unknown numeric keys remain f32-checked.
    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: 10 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    expectInvalidValueAt(
      () =>
        serializeDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.steps[0].value",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [
              {
                type: "page",
                root: {
                  type: "chart",
                  spec: {
                    type: "varianceBridge",
                    steps: [{ label: "A", kind: "total", value: 1e100, extraStepKey: 1e39 }],
                  },
                },
              },
            ],
          },
        ]),
      "pages[0].root.spec.steps[0].extraStepKey",
    );

    // Unknown own keys pass through serializeDocumentSpec so Rust deny_unknown_fields catches them.
    const withUnknown = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: 1e100, extraStepKey: 3 }],
              extraChartKey: "keep",
            },
          },
        },
      ],
    };
    const unknownJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [withUnknown]);
    expect(typeof unknownJson).toBe("string");
    if (typeof unknownJson === "string") {
      expect(unknownJson).toContain('"extraStepKey":3');
      expect(unknownJson).toContain('"extraChartKey":"keep"');
    }

    // Focused normalizers: -0 -> 0, f64, non-array, sparse hole, null/undefined entry, non-object, tuple yLim, empty marks omission, cycles.
    const normStep = normalizeVarianceBridgeStep(
      { label: "S", kind: "delta", value: -0 },
      "steps[0]",
    );
    expect(Object.is(normStep.value, 0)).toBe(true);
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeStep, undefined, [
          { label: "S", kind: "total", value: null },
          "steps[0]",
        ]),
      "steps[0].value",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeStep, undefined, [
          { label: "S", kind: "total", value: Number.POSITIVE_INFINITY },
          "steps[0]",
        ]),
      "steps[0].value",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: "bad" }, "spec"]),
      "spec.steps",
    );
    const sparseSteps: unknown[] = [];
    sparseSteps[1] = { label: "B", kind: "total", value: 10 };
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: sparseSteps }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [null] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [undefined] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeVarianceBridgeSpec, undefined, [{ steps: [42] }, "spec"]),
      "spec.steps[0]",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeVarianceBridgeSpec, undefined, [
          { steps: [{ label: "A", kind: "total", value: 1 }], yLim: [0, 10] },
          "spec",
        ]),
      "spec.yLim",
    );

    const omittedMarks = normalizeChartSpec(
      {
        type: "varianceBridge",
        steps: [{ label: "A", kind: "total", value: 1 }],
        marks: [],
      },
      "spec",
    );
    expect(Object.hasOwn(omittedMarks, "marks")).toBe(false);

    const cyclic: { type: "varianceBridge"; steps: unknown[] } = {
      type: "varianceBridge",
      steps: [],
    };
    cyclic.steps.push(cyclic);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclic, "spec"]),
      "spec.steps[0]",
    );
  });
});

describe("C03 Scenario 10 (validate): horizontalBars & groupedHorizontalBars WalkContext f64 boundary", () => {
  it("allows f64 > f32::MAX strictly on values/series[*].values/xLim/marks[*].value and enforces f32 on highlightIndex and unknown yLim", () => {
    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A", "B"],
              values: [-1e100, -0],
              highlightIndex: 0,
              xLim: { min: -2e100, max: 2e100 },
              marks: [
                { type: "referenceLine", value: 1.5e100 },
                { type: "callout", categoryIndex: 1, value: -1e100, text: "Low" },
              ],
            },
          },
        },
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "groupedHorizontalBars",
              categories: ["A", "B"],
              series: [{ name: "S", values: [1e100, -0] }],
              xLim: { min: -0, max: 2e100 },
              marks: [{ type: "referenceLine", value: 5e99 }],
            },
          },
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const hbRoot = normalized.pages[0]?.root;
    if (hbRoot?.type === "chart" && hbRoot.spec.type === "horizontalBars") {
      expect(Object.is(hbRoot.spec.values[1], 0)).toBe(true);
    }
    const ghbRoot = normalized.pages[1]?.root;
    if (ghbRoot?.type === "chart" && ghbRoot.spec.type === "groupedHorizontalBars") {
      expect(Object.is(ghbRoot.spec.series[0]?.values[1], 0)).toBe(true);
      expect(Object.is(ghbRoot.spec.xLim?.min, 0)).toBe(true);
    }

    // Strict f32 on highlightIndex.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A"],
              values: [1],
              highlightIndex: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.highlightIndex",
    );

    // Unknown yLim on horizontalBars and groupedHorizontalBars stays f32-checked (NOT f64).
    for (const chartType of ["horizontalBars", "groupedHorizontalBars"] as const) {
      const unknownYLimDoc = {
        ...baseDoc(),
        pages: [
          {
            type: "page",
            root: {
              type: "chart",
              spec:
                chartType === "horizontalBars"
                  ? { type: chartType, categories: ["A"], values: [1], yLim: { min: 0, max: 1e39 } }
                  : {
                      type: chartType,
                      categories: ["A"],
                      series: [{ name: "S", values: [1] }],
                      yLim: { min: 1e39, max: 2e39 },
                    },
            },
          },
        ],
      };
      expectInvalidValueAt(
        () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownYLimDoc]),
        chartType === "horizontalBars"
          ? "pages[0].root.spec.yLim.max"
          : "pages[0].root.spec.yLim.min",
      );
    }

    // Sparse holes & cycles in focused normalizers.
    const sparseNums: number[] = [];
    sparseNums[1] = 10;
    expectInvalidValueAt(
      () => normalizeHorizontalBarsSpec({ categories: ["A", "B"], values: sparseNums }, "spec"),
      "spec.values[0]",
    );
    const sparseSeries: unknown[] = [];
    sparseSeries[1] = { name: "S", values: [1] };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeGroupedHorizontalBarsSpec, undefined, [
          { categories: ["A"], series: sparseSeries },
          "spec",
        ]),
      "spec.series[0]",
    );
    const cyclicHb: {
      type: "horizontalBars";
      categories: string[];
      values: number[];
      xLim?: unknown;
    } = {
      type: "horizontalBars",
      categories: ["A"],
      values: [1],
    };
    cyclicHb.xLim = cyclicHb;
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicHb, "spec"]),
      "spec.xLim",
    );
    const cyclicGhb: { type: "groupedHorizontalBars"; categories: string[]; series: unknown[] } = {
      type: "groupedHorizontalBars",
      categories: ["A"],
      series: [],
    };
    cyclicGhb.series.push(cyclicGhb);
    expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicGhb, "spec"]),
      "spec.series[0]",
    );
  });

  it("walks footballField ranges/xLim/marks as f64, keeps legendNcol and unknown yLim f32, rejects cycles/sparse/non-array/null midpoint, and preserves unknown keys (C04 Scenario 9)", () => {
    const doc: DocumentSpec = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "box",
            child: {
              type: "chart",
              spec: {
                type: "footballField",
                ranges: [
                  { label: "DCF", low: -1e100, high: 2e100, midpoint: -0, color: "ink" },
                  { label: "Huge", low: 1e100, high: 3e100, midpoint: 2e100 },
                  { label: "Spot", low: -0, high: -0 },
                ],
                xLim: { min: -2e100, max: 4e100 },
                marks: [
                  { type: "referenceLine", value: 1.5e100, label: "Mid" },
                  { type: "callout", categoryIndex: 0, value: -1e100, text: "Low" },
                ],
              },
            },
          },
        },
      ],
    };

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (
      root?.type === "box" &&
      root.child?.type === "chart" &&
      root.child.spec.type === "footballField"
    ) {
      expect(Object.is(root.child.spec.ranges[0]?.midpoint, 0)).toBe(true);
      expect(root.child.spec.ranges[1]?.midpoint).toBe(2e100);
      expect(Object.is(root.child.spec.ranges[2]?.low, 0)).toBe(true);
      expect(Object.is(root.child.spec.ranges[2]?.high, 0)).toBe(true);
      expect(root.child.spec.xLim).toEqual({ min: -2e100, max: 4e100 });
    } else {
      expect.unreachable("expected box > chart > footballField");
    }

    // Order-independence: `ranges` appearing before `type` still uses f64.
    const rangesFirst = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              ranges: [{ label: "A", low: 1e100, high: 2e100, midpoint: 1.5e100 }],
              type: "footballField",
              extraUnknown: 42,
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [rangesFirst]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("1.5e+100");
      expect(serialized).toContain('"extraUnknown":42');
    }

    // Strict f32 on legendNcol and unknown yLim (NOT f64).
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2 }],
              legendNcol: 1e39,
            },
          }),
        ),
      "pages[0].root.spec.legendNcol",
    );
    const unknownYLim = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2 }],
              yLim: { min: 0, max: 1e39 },
            },
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [unknownYLim]),
      "pages[0].root.spec.yLim.max",
    );

    // Non-finite low/high/midpoint rejected with exact astPath.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "footballField",
              ranges: [{ label: "A", low: 1, high: 2, midpoint: Number.NaN }],
            },
          }),
        ),
      "pages[0].root.spec.ranges[0].midpoint",
    );

    // Focused normalizers: null midpoint, sparse holes, non-array, cycles, empty marks omission.
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldRange, undefined, [
          { label: "A", low: 10, high: 20, midpoint: null },
          "spec.ranges[0]",
        ]),
      "spec.ranges[0].midpoint",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldSpec, undefined, [{ ranges: "not-an-array" }, "spec"]),
      "spec.ranges",
    );
    const sparseRanges: unknown[] = [];
    sparseRanges[1] = { label: "B", low: 10, high: 20 };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeFootballFieldSpec, undefined, [{ ranges: sparseRanges }, "spec"]),
      "spec.ranges[0]",
    );
    const cyclicFf: { type: "footballField"; ranges: unknown[] } = {
      type: "footballField",
      ranges: [],
    };
    cyclicFf.ranges.push(cyclicFf);
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartSpec, undefined, [cyclicFf, "spec"]),
      "spec.ranges[0]",
    );
    expect(cycleErr.message).toMatch(/cyclic reference/);

    const noMarks = normalizeFootballFieldSpec(
      { ranges: [{ label: "A", low: -0, high: 1e100 }], marks: [] },
      "spec",
    );
    expect(Object.hasOwn(noMarks, "marks")).toBe(false);
    expect(Object.is(noMarks.ranges[0]?.low, 0)).toBe(true);
  });
});

describe("C05 Scenario 9 (validate): band, pointMarker & labelPlacement WalkContext and normalizers", () => {
  it("allows f64 > f32::MAX on band.span.{start,end} and pointMarker.value, keeps opacity and indices f32, normalizes -0, and rejects cycles/invalid tags", () => {
    const doc = baseDoc({
      type: "chart",
      spec: {
        type: "timelineBars",
        categories: ["Q1", "Q2", "Q3"],
        values: [10, 20, 30],
        yLim: { min: 0, max: 100 },
        marks: [
          {
            type: "referenceLine",
            value: -0,
            label: "Zero",
            labelPlacement: "legend",
            color: "ink",
            lineStyle: "dashed",
          },
          {
            type: "band",
            span: { type: "value", start: -1e308, end: 1e308 },
            label: "Extreme",
            labelPlacement: "inline",
            color: "#2563eb80",
            opacity: -0,
            edgeStyle: "dotted",
          },
          {
            type: "band",
            span: { type: "category", startIndex: -0, endIndex: 2 },
            label: "Period",
            labelPlacement: "legend",
          },
          {
            type: "pointMarker",
            categoryIndex: -0,
            value: 1e100,
            shape: "diamond",
            label: "Peak",
            labelPlacement: "legend",
            color: "ink",
          },
        ],
      },
    });

    const normalized = assertFiniteDocumentSpec(doc);
    expect(JSON.parse(serializeDocumentSpec(doc))).toEqual(normalized);
    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "timelineBars") {
      const [m0, m1, m2, m3] = root.spec.marks ?? [];
      expect(m0?.type === "referenceLine" && Object.is(m0.value, 0)).toBe(true);
      expect(m1?.type === "band" && Object.is(m1.opacity, 0)).toBe(true);
      expect(
        m1?.type === "band" &&
          m1.span.type === "value" &&
          m1.span.start === -1e308 &&
          m1.span.end === 1e308,
      ).toBe(true);
      expect(
        m2?.type === "band" && m2.span.type === "category" && Object.is(m2.span.startIndex, 0),
      ).toBe(true);
      expect(
        m3?.type === "pointMarker" && Object.is(m3.categoryIndex, 0) && m3.value === 1e100,
      ).toBe(true);
    } else {
      expect.unreachable("expected chart > timelineBars");
    }

    // Order-independent span/start before type still walks value span fields as f64.
    const unorderedBand = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              marks: [
                {
                  span: { start: -1e200, end: 1e200, type: "value" },
                  type: "band",
                },
                {
                  value: 2e200,
                  categoryIndex: 0,
                  type: "pointMarker",
                },
              ],
              values: [1],
              categories: ["A"],
              type: "timelineBars",
            },
          },
        },
      ],
    };
    const serialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [unorderedBand]);
    expect(typeof serialized).toBe("string");
    if (typeof serialized === "string") {
      expect(serialized).toContain("-1e+200");
      expect(serialized).toContain("2e+200");
    }

    // Strict f32 on band.opacity, category span indices, and pointMarker.categoryIndex.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "value", start: 0, end: 1 }, opacity: 1e39 }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].opacity",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "category", startIndex: 1e39, endIndex: 1 } }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].span.startIndex",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "pointMarker", categoryIndex: 1e39, value: 1e100 }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // Non-finite f64 values rejected with exact astPaths.
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "band", span: { type: "value", start: Number.NaN, end: 1 } }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].span.start",
    );
    expectInvalidValueAt(
      () =>
        assertFiniteDocumentSpec(
          baseDoc({
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A"],
              values: [1],
              marks: [{ type: "pointMarker", categoryIndex: 0, value: Number.POSITIVE_INFINITY }],
            },
          }),
        ),
      "pages[0].root.spec.marks[0].value",
    );

    // Focused normalizers: canonical key order, invalid tags, non-objects, and cycles.
    const normBand = normalizeChartMark(
      {
        edgeStyle: "dashed",
        opacity: -0,
        color: "ink",
        labelPlacement: "legend",
        label: "Band",
        span: { end: 1e200, start: -0, type: "value" },
        type: "band",
      },
      "marks[0]",
    );
    expect(Object.keys(normBand)).toEqual([
      "type",
      "span",
      "label",
      "labelPlacement",
      "color",
      "opacity",
      "edgeStyle",
    ]);
    if (normBand.type === "band") {
      expect(Object.keys(normBand.span)).toEqual(["type", "start", "end"]);
      expect(Object.is(normBand.opacity, 0)).toBe(true);
    }

    const normPm = normalizeChartMark(
      {
        color: "ink",
        labelPlacement: "inline",
        label: "Pt",
        shape: "plus",
        value: -0,
        categoryIndex: -0,
        type: "pointMarker",
      },
      "marks[1]",
    );
    expect(Object.keys(normPm)).toEqual([
      "type",
      "categoryIndex",
      "value",
      "shape",
      "label",
      "labelPlacement",
      "color",
    ]);

    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeBandSpan, undefined, [
          { type: "time", start: 0, end: 1 },
          "marks[0].span",
        ]),
      "marks[0].span.type",
    );
    expectInvalidValueAt(
      () => Reflect.apply(normalizeBandSpan, undefined, [null, "marks[0].span"]),
      "marks[0].span",
    );

    const cyclicBand: { type: "band"; span: unknown } = { type: "band", span: null };
    cyclicBand.span = cyclicBand;
    const cycleErr = expectInvalidValueAt(
      () => Reflect.apply(normalizeChartMark, undefined, [cyclicBand, "marks[0]"]),
      "marks[0].span.type",
    );
    expect(cycleErr.code).toBe("INVALID_VALUE");

    const cyclicSpan: { type: "band"; span: { type: "value"; start: number; end: number } } = {
      type: "band",
      span: { type: "value", start: 0, end: 1 },
    };
    const seen = new Set<object>([cyclicSpan.span]);
    expectInvalidValueAt(() => normalizeChartMark(cyclicSpan, "marks[0]", seen), "marks[0].span");

    const cyclicDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: { type: "timelineBars", categories: ["A"], values: [1], marks: [cyclicBand] },
          },
        },
      ],
    };
    const docCycleErr = expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [cyclicDoc]),
      "pages[0].root.spec.marks[0].span",
    );
    expect(docCycleErr.message).toMatch(/cyclic reference/);
  });

  it("rejects sparse array holes in raw DocumentSpec without silent null coercion (Scenario 15)", () => {
    const sparseValues: (number | null)[] = [];
    sparseValues[0] = 1;
    sparseValues[2] = 3;
    expect(1 in sparseValues).toBe(false);
    const rawDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["Q1", "Q2", "Q3"],
              series: [{ name: "Base", values: sparseValues }],
            },
          },
        },
      ],
    };
    const err = expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [rawDoc]),
      "pages[0].root.spec.series[0].values[1]",
    );
    expect(err.message).toMatch(/sparse/);
  });
});
