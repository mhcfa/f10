import { describe, expect, it } from "vitest";

import { document, page, pageSize } from "../src/builders.js";
import { F10Error, isF10Error } from "../src/errors.js";
import type { DocumentSpec, NodeSpec } from "../src/spec.js";
import {
  assertFiniteDocumentSpec,
  formatMapKey,
  normalizeFiniteNumber,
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

function expectInvalidValueAt(fn: () => unknown, expectedAstPath: string): void {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(Error);
  expect(caught).toBeInstanceOf(F10Error);
  if (isF10Error(caught)) {
    expect(caught.name).toBe("F10Error");
    expect(caught.code).toBe("INVALID_VALUE");
    expect(caught.astPath).toBe(expectedAstPath);
    expect(Object.hasOwn(caught, "astPath")).toBe(true);
    expect(caught.message.length).toBeGreaterThan(0);
  }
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
