import { describe, expect, it } from "vitest";

import { document, page, pageSize } from "../src/builders.js";
import { F10Error, isF10Error } from "../src/errors.js";
import type { DocumentSpec, NodeSpec } from "../src/spec.js";
import {
  assertFiniteDocumentSpec,
  assertNeverTag,
  formatMapKey,
  isPlainRecord,
  normalizeCellFillSpec,
  normalizeFillSpec,
  normalizeFiniteNumber,
  normalizeGridColumnTrack,
  normalizeGridRowTrack,
  normalizeInline,
  normalizeLinearGradient,
  normalizeListMarker,
  normalizeSlotSize,
  normalizeSpanStyle,
  normalizeTableBorderSpec,
  normalizeTableColumnWidth,
  serializeDocumentSpec,
} from "../src/validate.js";
import { baseDoc, expectInvalidValueAt } from "./helpers/assertions.js";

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

  it("accepts f64 values in stackedHorizontalBars via CHART_SPEC_WALK_FIELDS while rejecting NaN at exact astPath", () => {
    const valid = baseDoc({
      type: "chart",
      spec: {
        type: "stackedHorizontalBars",
        categories: ["Eng"],
        series: [{ name: "Core", values: [1e100] }],
        xLim: { min: -0, max: 2e100 },
        segmentLabels: "fit",
      },
    });
    const normalized = assertFiniteDocumentSpec(valid);
    const root = normalized.pages[0]?.root;
    if (root?.type === "chart" && root.spec.type === "stackedHorizontalBars") {
      expect(root.spec.series[0]?.values[0]).toBe(1e100);
      expect(Object.is(root.spec.xLim?.min, 0)).toBe(true);
    } else {
      expect.unreachable("expected stackedHorizontalBars chart");
    }

    const bad = baseDoc({
      type: "chart",
      spec: {
        type: "stackedHorizontalBars",
        categories: ["Eng"],
        series: [{ name: "Core", values: [Number.NaN] }],
      },
    });
    expectInvalidValueAt(
      () => assertFiniteDocumentSpec(bad),
      "pages[0].root.spec.series[0].values[0]",
    );
    expectInvalidValueAt(
      () => serializeDocumentSpec(bad),
      "pages[0].root.spec.series[0].values[0]",
    );
  });

  it("tightens isPlainRecord to Object.prototype and null-prototype objects and hardens assertNeverTag", () => {
    expect(isPlainRecord({})).toBe(true);
    expect(isPlainRecord({ a: 1 })).toBe(true);
    expect(isPlainRecord(Object.create(null))).toBe(true);

    class CustomRecord {
      readonly a = 1;
    }

    const nonPlain: readonly unknown[] = [
      null,
      undefined,
      0,
      "str",
      true,
      Symbol("s"),
      [],
      new Date(),
      new Map(),
      new Set(),
      /abc/,
      new Uint8Array([1]),
      new CustomRecord(),
      Object.create({ inherited: true }),
      new Number(1),
      new String("a"),
      new Boolean(true),
    ];
    for (const candidate of nonPlain) {
      expect(isPlainRecord(candidate)).toBe(false);
    }

    // assertNeverTag safely handles throwing `type` getters, symbols, null-proto, and hostile toString.
    const nullProtoTag: unknown = Object.create(null);
    const hostileVariants: readonly unknown[] = [
      {
        get type(): never {
          throw new Error("getter-boom");
        },
      },
      { type: Symbol("bad-tag") },
      { type: nullProtoTag },
      {
        type: {
          toString(): string {
            throw new Error("toString-boom");
          },
        },
      },
    ];
    for (const variant of hostileVariants) {
      const err = expectInvalidValueAt(
        () => Reflect.apply(assertNeverTag, undefined, [variant, "pages[0].root.fill"]),
        "pages[0].root.fill.type",
      );
      expect(err.message).toContain("pages[0].root.fill.type");
    }
  });

  it("validates zero-clone serializeDocumentSpec with full parity on toJSON hooks, sparse arrays, dense undefined, non-plain objects, cycles, DAGs, and frozen inputs", () => {
    // Deeply frozen spec with -0 and dense undefined array entries serializes without cloning/mutating.
    const sharedBox = Object.freeze({ type: "box" as const, radius: -0 });
    const frozenSpec = Object.freeze({
      defaultPageSize: Object.freeze({ width: 960, height: 540 }),
      themes: Object.freeze({
        light: Object.freeze({
          colors: Object.freeze({ ink: "#111827" }),
          fonts: Object.freeze({ sans: Object.freeze(["Instrument Sans"]) }),
          textStyles: Object.freeze({
            body: Object.freeze({
              fontRole: "sans",
              size: 10,
              weight: 400,
              leading: 14,
              letterSpacing: -0,
              color: "ink",
            }),
          }),
          tableStyles: Object.freeze({}),
        }),
      }),
      defaultTheme: "light",
      pages: Object.freeze([
        Object.freeze({
          type: "page" as const,
          root: Object.freeze({
            type: "stack" as const,
            gap: -0,
            children: Object.freeze([
              Object.freeze({ size: Object.freeze({ type: "auto" as const }), node: sharedBox }),
              Object.freeze({ size: Object.freeze({ type: "auto" as const }), node: sharedBox }),
            ]),
          }),
        }),
      ]),
    });

    const jsonFromFrozen = serializeDocumentSpec(frozenSpec);
    expect(jsonFromFrozen).toBe(JSON.stringify(assertFiniteDocumentSpec(frozenSpec)));
    expect(Object.is(sharedBox.radius, -0)).toBe(true);

    // Dense array with explicit `undefined` serializes to `null` identically across both paths.
    const denseUndefDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: [1, undefined, -0] } }],
    };
    const denseJson: unknown = Reflect.apply(serializeDocumentSpec, undefined, [denseUndefDoc]);
    const denseCloned: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [
      denseUndefDoc,
    ]);
    expect(denseJson).toBe(JSON.stringify(denseCloned));
    expect(denseJson).toContain('"extra":[1,null,0]');

    // Sparse array holes fail at exact index astPath in both assertFiniteDocumentSpec and serializeDocumentSpec.
    const sparseArr: unknown[] = [];
    sparseArr.length = 2;
    sparseArr[0] = 1;
    const sparseDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: sparseArr } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [sparseDoc]),
      "pages[0].root.extra[1]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [sparseDoc]),
      "pages[0].root.extra[1]",
    );

    // Shared object reused across f64 chart values and f32 normal context: f32 overflow still caught in normal context.
    const sharedLarge = { min: 1e100, max: 2e100 };
    const sharedMixedContextDoc = {
      ...baseDoc(),
      pages: [
        {
          type: "page",
          root: {
            type: "stack",
            children: [
              {
                node: {
                  type: "chart",
                  spec: {
                    type: "timelineBars",
                    categories: ["A"],
                    values: [1e100],
                    yLim: sharedLarge,
                  },
                },
              },
              {
                node: {
                  type: "box",
                  extra: sharedLarge,
                },
              },
            ],
          },
        },
      ],
    };
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [sharedMixedContextDoc]),
      "pages[0].root.children[1].node.extra.min",
    );
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [sharedMixedContextDoc]),
      "pages[0].root.children[1].node.extra.min",
    );

    // Nested non-plain objects (Date/Map/Set/RegExp/Uint8Array) rejected in both paths.
    for (const nonPlain of [new Date(), new Map(), new Set(), /re/, new Uint8Array([1])]) {
      const badObjDoc = {
        ...baseDoc(),
        pages: [{ type: "page", root: { type: "box", extra: nonPlain } }],
      };
      expectInvalidValueAt(
        () => Reflect.apply(serializeDocumentSpec, undefined, [badObjDoc]),
        "pages[0].root.extra",
      );
      expectInvalidValueAt(
        () => Reflect.apply(assertFiniteDocumentSpec, undefined, [badObjDoc]),
        "pages[0].root.extra",
      );
    }

    // Non-enumerable own `toJSON` on nested plain object, null-prototype object, root, and array are rejected.
    const nonEnumToJsonObj: Record<string, unknown> = { ok: 1 };
    Object.defineProperty(nonEnumToJsonObj, "toJSON", {
      value: () => ({ width: Number.NaN }),
      enumerable: false,
      configurable: true,
    });
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [{ type: "page", root: { type: "box", extra: nonEnumToJsonObj } }],
          },
        ]),
      "pages[0].root.extra.toJSON",
    );

    const nullProtoToJson: unknown = Object.create(null);
    if (typeof nullProtoToJson === "object" && nullProtoToJson !== null) {
      Reflect.defineProperty(nullProtoToJson, "toJSON", {
        value: () => ({ width: Number.NaN }),
        enumerable: false,
        configurable: true,
      });
    }
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [{ type: "page", root: { type: "box", extra: nullProtoToJson } }],
          },
        ]),
      "pages[0].root.extra.toJSON",
    );

    const rootNonEnumToJson = baseDoc();
    Object.defineProperty(rootNonEnumToJson, "toJSON", {
      value: () => ({ width: Number.NaN }),
      enumerable: false,
      configurable: true,
    });
    expectInvalidValueAt(() => serializeDocumentSpec(rootNonEnumToJson), "toJSON");

    const arrayNonEnumToJson = [1, 2];
    Object.defineProperty(arrayNonEnumToJson, "toJSON", {
      value: () => [Number.NaN],
      enumerable: false,
      configurable: true,
    });
    expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [{ type: "page", root: { type: "box", extra: arrayNonEnumToJson } }],
          },
        ]),
      "pages[0].root.extra.toJSON",
    );

    // Hostile non-enumerable `toJSON` getter throwing is caught and wrapped in F10Error("INVALID_VALUE").
    const hostileToJsonObj: Record<string, unknown> = {};
    Object.defineProperty(hostileToJsonObj, "toJSON", {
      get(): never {
        throw new Error("tojson-getter-boom");
      },
      enumerable: false,
      configurable: true,
    });
    const hostileToJsonErr = expectInvalidValueAt(
      () =>
        Reflect.apply(serializeDocumentSpec, undefined, [
          {
            ...baseDoc(),
            pages: [{ type: "page", root: { type: "box", extra: hostileToJsonObj } }],
          },
        ]),
      "pages[0].root.extra.toJSON",
    );
    expect(hostileToJsonErr.cause).toBeInstanceOf(Error);

    // Non-function `toJSON` data property passes walk and is preserved for Rust deny_unknown_fields.
    const nonFnToJsonDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "box", extra: { toJSON: 42 } } }],
    };
    const nonFnSerialized: unknown = Reflect.apply(serializeDocumentSpec, undefined, [
      nonFnToJsonDoc,
    ]);
    expect(nonFnSerialized).toContain('"toJSON":42');

    // Inherited Object.prototype.toJSON and Array.prototype.toJSON functions are rejected.
    const objProto: unknown = Object.getPrototypeOf({});
    if (typeof objProto === "object" && objProto !== null) {
      Reflect.defineProperty(objProto, "toJSON", {
        value: () => ({ width: Number.NaN }),
        configurable: true,
        writable: true,
      });
      try {
        expectInvalidValueAt(() => serializeDocumentSpec(baseDoc()), "toJSON");
      } finally {
        Reflect.deleteProperty(objProto, "toJSON");
      }
    }

    const arrProto: unknown = Object.getPrototypeOf([]);
    if (typeof arrProto === "object" && arrProto !== null) {
      Reflect.defineProperty(arrProto, "toJSON", {
        value: () => [Number.NaN],
        configurable: true,
        writable: true,
      });
      try {
        expectInvalidValueAt(
          () => serializeDocumentSpec(baseDoc()),
          'themes["light"].fonts["sans"].toJSON',
        );
      } finally {
        Reflect.deleteProperty(arrProto, "toJSON");
      }
    }

    // Non-enumerable own `type` tags do not unlock f64 context in either assertFiniteDocumentSpec
    // or serializeDocumentSpec (1:1 parity with own enumerable serialization keys).
    const nonEnumChartSpec: Record<string, unknown> = { categories: ["A"], values: [1e100] };
    Object.defineProperty(nonEnumChartSpec, "type", {
      value: "timelineBars",
      enumerable: false,
      configurable: true,
    });
    const nonEnumChartDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", spec: nonEnumChartSpec } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [nonEnumChartDoc]),
      "pages[0].root.spec.values[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [nonEnumChartDoc]),
      "pages[0].root.spec.values[0]",
    );

    // Null-prototype chart spec honors enumerable `type` for f64 and ignores non-enumerable `type`.
    const nullProtoNonEnumChart: unknown = Object.create(null);
    if (typeof nullProtoNonEnumChart === "object" && nullProtoNonEnumChart !== null) {
      Reflect.defineProperty(nullProtoNonEnumChart, "type", {
        value: "timelineBars",
        enumerable: false,
        configurable: true,
      });
      Reflect.set(nullProtoNonEnumChart, "categories", ["A"]);
      Reflect.set(nullProtoNonEnumChart, "values", [1e100]);
    }
    const nullProtoNonEnumDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", spec: nullProtoNonEnumChart } }],
    };
    expectInvalidValueAt(
      () => Reflect.apply(assertFiniteDocumentSpec, undefined, [nullProtoNonEnumDoc]),
      "pages[0].root.spec.values[0]",
    );
    expectInvalidValueAt(
      () => Reflect.apply(serializeDocumentSpec, undefined, [nullProtoNonEnumDoc]),
      "pages[0].root.spec.values[0]",
    );

    const nullProtoEnumChart: unknown = Object.create(null);
    if (typeof nullProtoEnumChart === "object" && nullProtoEnumChart !== null) {
      Reflect.set(nullProtoEnumChart, "type", "timelineBars");
      Reflect.set(nullProtoEnumChart, "categories", ["A"]);
      Reflect.set(nullProtoEnumChart, "values", [1e100]);
    }
    const nullProtoEnumDoc = {
      ...baseDoc(),
      pages: [{ type: "page", root: { type: "chart", spec: nullProtoEnumChart } }],
    };
    const serializedNullProtoChart: unknown = Reflect.apply(serializeDocumentSpec, undefined, [
      nullProtoEnumDoc,
    ]);
    const clonedNullProtoChart: unknown = Reflect.apply(assertFiniteDocumentSpec, undefined, [
      nullProtoEnumDoc,
    ]);
    expect(serializedNullProtoChart).toBe(JSON.stringify(clonedNullProtoChart));
  });

  it("enforces plain-object checks and rejects unknown own keys (including undefined) across all focused sub-spec normalizers", () => {
    const validGrad = {
      start: { x: 0, y: 0 },
      end: { x: 1, y: 1 },
      stops: [
        { offset: 0, color: "bg" },
        { offset: 1, color: "ink" },
      ],
    };

    // Tagged vs untagged linearGradient policy: normalizeLinearGradient forbids `type` by default,
    // while normalizeFillSpec / normalizeCellFillSpec accept `type: "linearGradient"` and reject extras.
    expect(normalizeFillSpec({ type: "linearGradient", ...validGrad }, "fill")).toEqual({
      type: "linearGradient",
      ...validGrad,
    });
    expect(normalizeCellFillSpec({ type: "linearGradient", ...validGrad }, "fill")).toEqual({
      type: "linearGradient",
      ...validGrad,
    });
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeLinearGradient, undefined, [
          { type: "linearGradient", ...validGrad },
          "fill",
        ]),
      "fill.type",
    );

    // Sparse stops and runs holes are rejected with exact astPath.
    const sparseStops: unknown[] = [];
    sparseStops[1] = { offset: 1, color: "ink" };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeLinearGradient, undefined, [
          { ...validGrad, stops: sparseStops },
          "fill",
        ]),
      "fill.stops[0]",
    );
    const sparseRuns: unknown[] = [];
    sparseRuns[1] = { type: "text", text: "ok" };
    expectInvalidValueAt(
      () =>
        Reflect.apply(normalizeInline, undefined, [
          { type: "strong", runs: sparseRuns },
          "runs[0]",
        ]),
      "runs[0].runs[0]",
    );

    // Non-plain objects rejected across all focused normalizers.
    const customProto: unknown = Object.create({ type: "auto" });
    const nonPlain: readonly unknown[] = [null, 42, "bad", [], new Date(), customProto];
    for (const bad of nonPlain) {
      expectInvalidValueAt(
        () => Reflect.apply(normalizeLinearGradient, undefined, [bad, "fill"]),
        "fill",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeFillSpec, undefined, [bad, "fill"]),
        "fill",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeCellFillSpec, undefined, [bad, "fill"]),
        "fill",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeTableBorderSpec, undefined, [bad, "border"]),
        "border",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeSlotSize, undefined, [bad, "size"]),
        "size",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeGridColumnTrack, undefined, [bad, "col"]),
        "col",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeGridRowTrack, undefined, [bad, "row"]),
        "row",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeSpanStyle, undefined, [bad, "style"]),
        "style",
      );
      expectInvalidValueAt(() => Reflect.apply(normalizeInline, undefined, [bad, "run"]), "run");
      expectInvalidValueAt(
        () => Reflect.apply(normalizeListMarker, undefined, [bad, "marker"]),
        "marker",
      );
      expectInvalidValueAt(
        () => Reflect.apply(normalizeTableColumnWidth, undefined, [bad, "width"]),
        "width",
      );
    }

    // Unknown own keys (both defined and undefined values) rejected across every focused normalizer & variant.
    for (const extraVal of [1, undefined]) {
      const cases: readonly (readonly [
        (...args: never[]) => unknown,
        readonly unknown[],
        string,
      ])[] = [
        [normalizeLinearGradient, [{ ...validGrad, typo: extraVal }, "fill"], "fill.typo"],
        [
          normalizeLinearGradient,
          [{ ...validGrad, start: { x: 0, y: 0, typo: extraVal } }, "fill"],
          "fill.start.typo",
        ],
        [
          normalizeLinearGradient,
          [{ ...validGrad, stops: [{ offset: 0, color: "bg", typo: extraVal }] }, "fill"],
          "fill.stops[0].typo",
        ],
        [normalizeFillSpec, [{ type: "solid", color: "ink", typo: extraVal }, "fill"], "fill.typo"],
        [normalizeCellFillSpec, [{ type: "none", typo: extraVal }, "fill"], "fill.typo"],
        [
          normalizeCellFillSpec,
          [{ type: "solid", color: "ink", typo: extraVal }, "fill"],
          "fill.typo",
        ],
        [
          normalizeTableBorderSpec,
          [{ type: "solid", weight: 1, color: "ink", typo: extraVal }, "border"],
          "border.typo",
        ],
        [
          normalizeTableBorderSpec,
          [{ type: "dashed", weight: 1, color: "ink", typo: extraVal }, "border"],
          "border.typo",
        ],
        [
          normalizeTableBorderSpec,
          [{ type: "dotted", weight: 1, color: "ink", typo: extraVal }, "border"],
          "border.typo",
        ],
        [
          normalizeTableBorderSpec,
          [{ type: "double", weight: 1, gap: 1, color: "ink", typo: extraVal }, "border"],
          "border.typo",
        ],
        [normalizeSlotSize, [{ type: "auto", typo: extraVal }, "size"], "size.typo"],
        [normalizeSlotSize, [{ type: "flex", weight: 1, typo: extraVal }, "size"], "size.typo"],
        [normalizeGridColumnTrack, [{ type: "pt", value: 100, typo: extraVal }, "col"], "col.typo"],
        [normalizeGridColumnTrack, [{ type: "fr", weight: 1, typo: extraVal }, "col"], "col.typo"],
        [normalizeGridRowTrack, [{ type: "auto", typo: extraVal }, "row"], "row.typo"],
        [normalizeSpanStyle, [{ color: "ink", typo: extraVal }, "style"], "style.typo"],
        [normalizeInline, [{ type: "text", text: "hi", typo: extraVal }, "run"], "run.typo"],
        [normalizeInline, [{ type: "strong", runs: [], typo: extraVal }, "run"], "run.typo"],
        [normalizeInline, [{ type: "emph", runs: [], typo: extraVal }, "run"], "run.typo"],
        [normalizeInline, [{ type: "sup", runs: [], typo: extraVal }, "run"], "run.typo"],
        [
          normalizeInline,
          [{ type: "link", href: "https://example.com", runs: [], typo: extraVal }, "run"],
          "run.typo",
        ],
        [
          normalizeInline,
          [{ type: "span", style: {}, runs: [], typo: extraVal }, "run"],
          "run.typo",
        ],
        [normalizeInline, [{ type: "pageNumber", typo: extraVal }, "run"], "run.typo"],
        [normalizeInline, [{ type: "totalPages", typo: extraVal }, "run"], "run.typo"],
        [normalizeInline, [{ type: "pageRef", targetId: "p1", typo: extraVal }, "run"], "run.typo"],
        [normalizeListMarker, [{ type: "disc", size: 4, typo: extraVal }, "marker"], "marker.typo"],
        [
          normalizeListMarker,
          [{ type: "square", size: 4, typo: extraVal }, "marker"],
          "marker.typo",
        ],
        [
          normalizeListMarker,
          [{ type: "dash", width: 4, thickness: 1, typo: extraVal }, "marker"],
          "marker.typo",
        ],
        [
          normalizeListMarker,
          [{ type: "number", start: 1, typo: extraVal }, "marker"],
          "marker.typo",
        ],
        [normalizeTableColumnWidth, [{ type: "auto", typo: extraVal }, "width"], "width.typo"],
        [
          normalizeTableColumnWidth,
          [{ type: "pt", value: 80, typo: extraVal }, "width"],
          "width.typo",
        ],
        [
          normalizeTableColumnWidth,
          [{ type: "fr", weight: 1, typo: extraVal }, "width"],
          "width.typo",
        ],
      ];
      for (const [fn, args, expectedPath] of cases) {
        expectInvalidValueAt(() => {
          Reflect.apply(fn, undefined, args);
        }, expectedPath);
      }
    }

    // Tagged-union normalizers require own enumerable `type`: inherited Object.prototype.type
    // and non-enumerable own `type` are rejected at `<astPath>.type`, while null-prototype objects
    // with own enumerable `type` succeed.
    const taggedCases: readonly (readonly [
      (...args: never[]) => unknown,
      string,
      Record<string, unknown>,
      string,
    ])[] = [
      [normalizeFillSpec, "solid", { color: "ink" }, "fill"],
      [normalizeCellFillSpec, "none", {}, "fill"],
      [normalizeTableBorderSpec, "solid", { weight: 1, color: "ink" }, "border"],
      [normalizeSlotSize, "auto", {}, "size"],
      [normalizeGridColumnTrack, "pt", { value: 80 }, "col"],
      [normalizeGridRowTrack, "auto", {}, "row"],
      [normalizeInline, "pageNumber", {}, "run"],
      [normalizeListMarker, "disc", { size: 4 }, "marker"],
      [normalizeTableColumnWidth, "auto", {}, "width"],
    ];

    const objProto: unknown = Object.getPrototypeOf({});
    for (const [fn, tag, fields, path] of taggedCases) {
      // Non-enumerable own `type` fails at `<path>.type`.
      const nonEnum: Record<string, unknown> = { ...fields };
      Object.defineProperty(nonEnum, "type", {
        value: tag,
        enumerable: false,
        configurable: true,
      });
      expectInvalidValueAt(() => {
        Reflect.apply(fn, undefined, [nonEnum, path]);
      }, `${path}.type`);

      // Inherited Object.prototype `type` fails at `<path>.type`.
      if (typeof objProto === "object" && objProto !== null) {
        Reflect.defineProperty(objProto, "type", {
          value: tag,
          enumerable: false,
          configurable: true,
          writable: true,
        });
        try {
          expectInvalidValueAt(() => {
            Reflect.apply(fn, undefined, [{ ...fields }, path]);
          }, `${path}.type`);
        } finally {
          Reflect.deleteProperty(objProto, "type");
        }
      }

      // Null-prototype object with own enumerable `type` succeeds.
      const nullProto: unknown = Object.assign(Object.create(null), { type: tag, ...fields });
      expect(Reflect.apply(fn, undefined, [nullProto, path])).toEqual({ type: tag, ...fields });
    }
  });
});
