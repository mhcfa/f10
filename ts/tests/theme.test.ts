import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../src/errors.js";
import type { ThemeSpec } from "../src/spec.js";
import type { TableStylePatch } from "../src/theme.js";
import { appendFallbackFonts, extendTheme, theme } from "../src/theme.js";

function expectInvalidValueAt(fn: () => unknown, expectedAstPath: string): void {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(F10Error);
  if (isF10Error(caught)) {
    expect(caught.code).toBe("INVALID_VALUE");
    expect(caught.astPath).toBe(expectedAstPath);
  }
}

function makeBaseTheme(): ThemeSpec {
  return theme({
    colors: {
      bg: "#ffffff",
      surface: "#f8fafc",
      ink: "#111827",
      accent: "#1d4ed8",
      border: "#cbd5e1",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["IBM Plex Mono"],
    },
    textStyles: {
      body: {
        fontRole: "sans",
        size: 10,
        weight: 400,
        leading: 14,
        color: "ink",
        strongWeight: 600,
        strongColor: "accent",
        linkColor: "accent",
        linkUnderline: true,
        tnum: false,
      },
      tableHeader: {
        fontRole: "sans",
        size: 9,
        weight: 600,
        leading: 12,
        color: "bg",
      },
    },
    tableStyles: {
      financial: {
        cellPadding: [4, 6],
        headerPadding: 6,
        valign: "center",
        textStyle: "body",
        headerTextStyle: "tableHeader",
        baseFill: "bg",
        headerFill: "accent",
        stripeFill: "surface",
        headerBottom: { type: "solid", weight: 1, color: "ink" },
        rowRule: { type: "dotted", weight: 0.5, color: "border" },
        totalBottom: { type: "double", weight: 0.75, gap: 1.5, color: "ink" },
      },
    },
  });
}

describe("theme", () => {
  it("lowers tableStyles shorthands and defaults omitted tableStyles to empty object", () => {
    const base = makeBaseTheme();
    expect(base.tableStyles.financial).toEqual({
      cellPadding: { top: 4, right: 6, bottom: 4, left: 6 },
      headerPadding: { top: 6, right: 6, bottom: 6, left: 6 },
      valign: "center",
      textStyle: "body",
      headerTextStyle: "tableHeader",
      baseFill: { type: "solid", color: "bg" },
      headerFill: { type: "solid", color: "accent" },
      stripeFill: { type: "solid", color: "surface" },
      headerBottom: { type: "solid", weight: 1, color: "ink" },
      rowRule: { type: "dotted", weight: 0.5, color: "border" },
      totalBottom: { type: "double", weight: 0.75, gap: 1.5, color: "ink" },
    });

    const minimal = theme({
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
    });
    expect(minimal.tableStyles).toEqual({});
  });

  it("rejects non-finite numbers inside textStyles and tableStyles with exact astPath", () => {
    expectInvalidValueAt(
      () =>
        theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            'a"b': { fontRole: "sans", size: Number.NaN, weight: 400, leading: 14, color: "ink" },
          },
        }),
      'textStyles["a\\"b"].size',
    );

    expectInvalidValueAt(
      () =>
        theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {
            financial: {
              cellPadding: [4, Number.POSITIVE_INFINITY],
              textStyle: "body",
            },
          },
        }),
      'tableStyles["financial"].cellPadding.right',
    );

    expectInvalidValueAt(
      () =>
        theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
          tableStyles: {
            financial: {
              cellPadding: 4,
              textStyle: "body",
              totalBottom: { type: "double", weight: 1, gap: 1e39, color: "ink" },
            },
          },
        }),
      'tableStyles["financial"].totalBottom.gap',
    );
  });

  it("rejects null optional fields in both textStyles and tableStyles inside theme() and projects canonical keys", () => {
    const nullTableFillInput = {
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {
        financial: {
          cellPadding: 4,
          textStyle: "body",
          stripeFill: null,
        },
      },
    };
    expectInvalidValueAt(
      () => Reflect.apply(theme, undefined, [nullTableFillInput]),
      'tableStyles["financial"].stripeFill',
    );

    for (const field of [
      "italic",
      "letterSpacing",
      "strongWeight",
      "strongColor",
      "linkColor",
      "linkUnderline",
      "tnum",
    ] as const) {
      const nullTextFieldInput = {
        colors: { ink: "#111827" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
            [field]: null,
          },
        },
      };
      expectInvalidValueAt(
        () => Reflect.apply(theme, undefined, [nullTextFieldInput]),
        `textStyles["body"].${field}`,
      );
    }

    const withExtras = {
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink", extra: 1 },
      },
      tableStyles: {
        basic: { cellPadding: 4, textStyle: "body", extra: 1 },
      },
    };
    const built = theme(withExtras);
    expect(Object.hasOwn(built.textStyles.body ?? {}, "extra")).toBe(false);
    expect(Object.hasOwn(built.tableStyles.basic ?? {}, "extra")).toBe(false);
  });
});

describe("extendTheme", () => {
  it("deeply preserves base immutability, merges updates, clears optional fields via null, and adds complete new styles", () => {
    const base = makeBaseTheme();
    const baseSnapshot = structuredClone(base);

    const dark = extendTheme(base, {
      colors: {
        bg: "#0f172a",
        ink: "#f8fafc",
        muted: "#94a3b8",
      },
      fonts: {
        sans: ["Instrument Sans", "Noto Sans SC"],
      },
      textStyles: {
        body: {
          strongColor: null,
          linkUnderline: null,
          tnum: true,
        },
        caption: {
          fontRole: "sans",
          size: 8,
          weight: 400,
          leading: 11,
          color: "muted",
          strongColor: null,
        },
      },
      tableStyles: {
        financial: {
          cellPadding: 8,
          stripeFill: null,
          rowRule: null,
          headerFill: "#1e293b",
          totalTop: { type: "solid", weight: 0.75, color: "ink" },
        },
        compact: {
          cellPadding: [2, 4],
          textStyle: "caption",
          baseFill: "bg",
          rowRule: null,
        },
      },
    });

    // Base theme must be 100% untouched.
    expect(base).toEqual(baseSnapshot);

    // Colors merged cleanly.
    expect(dark.colors).toEqual({
      bg: "#0f172a",
      surface: "#f8fafc",
      ink: "#f8fafc",
      accent: "#1d4ed8",
      border: "#cbd5e1",
      muted: "#94a3b8",
    });

    // Fonts replaced per-role while keeping untouched roles.
    expect(dark.fonts).toEqual({
      sans: ["Instrument Sans", "Noto Sans SC"],
      mono: ["IBM Plex Mono"],
    });
    expect(dark.fonts.mono).not.toBe(base.fonts.mono);

    // Existing textStyle merged with null-cleared fields omitted (not undefined).
    expect(dark.textStyles.body).toEqual({
      fontRole: "sans",
      size: 10,
      weight: 400,
      leading: 14,
      color: "ink",
      strongWeight: 600,
      linkColor: "accent",
      tnum: true,
    });
    expect(Object.hasOwn(dark.textStyles.body ?? {}, "strongColor")).toBe(false);
    expect(Object.hasOwn(dark.textStyles.body ?? {}, "linkUnderline")).toBe(false);

    // New complete textStyle added cleanly without null-cleared keys.
    expect(dark.textStyles.caption).toEqual({
      fontRole: "sans",
      size: 8,
      weight: 400,
      leading: 11,
      color: "muted",
    });
    expect(Object.hasOwn(dark.textStyles.caption ?? {}, "strongColor")).toBe(false);

    // Existing tableStyle merged, shorthands normalized, null-cleared keys omitted.
    expect(dark.tableStyles.financial).toEqual({
      cellPadding: { top: 8, right: 8, bottom: 8, left: 8 },
      headerPadding: { top: 6, right: 6, bottom: 6, left: 6 },
      valign: "center",
      textStyle: "body",
      headerTextStyle: "tableHeader",
      baseFill: { type: "solid", color: "bg" },
      headerFill: { type: "solid", color: "#1e293b" },
      headerBottom: { type: "solid", weight: 1, color: "ink" },
      totalTop: { type: "solid", weight: 0.75, color: "ink" },
      totalBottom: { type: "double", weight: 0.75, gap: 1.5, color: "ink" },
    });
    expect(Object.hasOwn(dark.tableStyles.financial ?? {}, "stripeFill")).toBe(false);
    expect(Object.hasOwn(dark.tableStyles.financial ?? {}, "rowRule")).toBe(false);

    // New complete tableStyle added cleanly.
    expect(dark.tableStyles.compact).toEqual({
      cellPadding: { top: 2, right: 4, bottom: 2, left: 4 },
      textStyle: "caption",
      baseFill: { type: "solid", color: "bg" },
    });
    expect(Object.hasOwn(dark.tableStyles.compact ?? {}, "rowRule")).toBe(false);
  });

  it("rejects non-finite patches inside extendTheme with exact astPath", () => {
    const base = makeBaseTheme();

    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          textStyles: {
            body: { letterSpacing: Number.NEGATIVE_INFINITY },
          },
        }),
      'textStyles["body"].letterSpacing',
    );

    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          tableStyles: {
            financial: {
              cellPadding: { top: Number.NaN },
            },
          },
        }),
      'tableStyles["financial"].cellPadding.top',
    );

    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          tableStyles: {
            financial: {
              rowRule: { type: "solid", weight: 1e39, color: "border" },
            },
          },
        }),
      'tableStyles["financial"].rowRule.weight',
    );
  });

  it("throws F10Error INVALID_VALUE when introducing an incomplete new textStyle or tableStyle", () => {
    const base = makeBaseTheme();

    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          textStyles: {
            incomplete: {
              fontRole: "sans",
              size: 12,
            },
          },
        }),
      'textStyles["incomplete"]',
    );

    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          tableStyles: {
            incomplete: {
              textStyle: "body",
            },
          },
        }),
      'tableStyles["incomplete"]',
    );
  });

  it("rejects null on required fields of existing or newly introduced styles in extendTheme()", () => {
    const base = makeBaseTheme();

    for (const field of ["fontRole", "size", "weight", "leading", "color"] as const) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(extendTheme, undefined, [
            base,
            { textStyles: { body: { [field]: null } } },
          ]),
        `textStyles["body"].${field}`,
      );
    }

    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          base,
          {
            textStyles: {
              heading: { fontRole: "sans", size: null, weight: 700, leading: 18, color: "ink" },
            },
          },
        ]),
      'textStyles["heading"].size',
    );

    for (const field of ["cellPadding", "textStyle"] as const) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(extendTheme, undefined, [
            base,
            { tableStyles: { financial: { [field]: null } } },
          ]),
        `tableStyles["financial"].${field}`,
      );
    }
  });
});

describe("appendFallbackFonts", () => {
  it("appends deduplicated families immutably and rejects unknown roles with UNKNOWN_FONT_ROLE", () => {
    const base = makeBaseTheme();
    const baseSnapshot = structuredClone(base);

    const withCjk = appendFallbackFonts(base, {
      sans: ["Noto Sans SC", "Instrument Sans", "Noto Sans SC"],
    });

    expect(base).toEqual(baseSnapshot);
    expect(withCjk.fonts.sans).toEqual(["Instrument Sans", "Noto Sans SC"]);
    expect(withCjk.fonts.mono).toEqual(["IBM Plex Mono"]);
    expect(withCjk.fonts.mono).not.toBe(base.fonts.mono);

    let caught: unknown;
    try {
      appendFallbackFonts(base, {
        serif: ["Noto Serif"],
      });
    } catch (err) {
      caught = err;
    }
    expect(caught).toBeInstanceOf(F10Error);
    if (isF10Error(caught)) {
      expect(caught.code).toBe("UNKNOWN_FONT_ROLE");
      expect(caught.astPath).toBe('fonts["serif"]');
    }
  });

  it("preserves __proto__ keys without prototype mutation and ignores inherited Object.prototype keys", () => {
    const parsedThemeInput: unknown = JSON.parse(
      '{"colors":{"__proto__":"#111827"},"fonts":{"__proto__":["Instrument Sans"]},"textStyles":{"__proto__":{"fontRole":"__proto__","size":10,"weight":400,"leading":14,"color":"__proto__"}},"tableStyles":{"__proto__":{"cellPadding":{"top":4,"right":6,"bottom":4,"left":6},"textStyle":"__proto__"}}}',
    );
    const created: unknown = Reflect.apply(theme, undefined, [parsedThemeInput]);
    expect(typeof created).toBe("object");
    if (typeof created === "object" && created !== null) {
      const createdJson = JSON.stringify(created);
      expect(createdJson).toContain('"colors":{"__proto__":"#111827"}');
      expect(createdJson).toContain('"fonts":{"__proto__":["Instrument Sans"]}');
      expect(createdJson).toContain('"textStyles":{"__proto__":');
      expect(createdJson).toContain('"tableStyles":{"__proto__":');

      for (const mapKey of ["colors", "fonts", "textStyles", "tableStyles"]) {
        const mapVal: unknown = Reflect.get(created, mapKey);
        if (typeof mapVal === "object" && mapVal !== null) {
          expect(Object.getPrototypeOf(mapVal)).toBe(Object.prototype);
          expect(Object.hasOwn(mapVal, "__proto__")).toBe(true);
        }
      }

      const parsedPatch: unknown = JSON.parse(
        '{"colors":{"__proto__":"#000000"},"fonts":{"__proto__":["IBM Plex Mono"]},"textStyles":{"__proto__":{"size":12}},"tableStyles":{"__proto__":{"cellPadding":[2,4]}}}',
      );
      const extended: unknown = Reflect.apply(extendTheme, undefined, [created, parsedPatch]);
      expect(JSON.stringify(extended)).toContain('"colors":{"__proto__":"#000000"}');
      expect(JSON.stringify(extended)).toContain('"size":12');
      if (typeof extended === "object" && extended !== null) {
        for (const mapKey of ["colors", "fonts", "textStyles", "tableStyles"]) {
          const mapVal: unknown = Reflect.get(extended, mapKey);
          if (typeof mapVal === "object" && mapVal !== null) {
            expect(Object.getPrototypeOf(mapVal)).toBe(Object.prototype);
            expect(Object.hasOwn(mapVal, "__proto__")).toBe(true);
          }
        }
      }

      const parsedFallbacks: unknown = JSON.parse('{"__proto__":["Noto Sans SC"]}');
      const withFallback: unknown = Reflect.apply(appendFallbackFonts, undefined, [
        created,
        parsedFallbacks,
      ]);
      expect(JSON.stringify(withFallback)).toContain(
        '"fonts":{"__proto__":["Instrument Sans","Noto Sans SC"]}',
      );
      if (typeof withFallback === "object" && withFallback !== null) {
        const fontsMap: unknown = Reflect.get(withFallback, "fonts");
        if (typeof fontsMap === "object" && fontsMap !== null) {
          expect(Object.getPrototypeOf(fontsMap)).toBe(Object.prototype);
          expect(Object.hasOwn(fontsMap, "__proto__")).toBe(true);
        }
      }
    }

    // Inherited Object.prototype keys must never be treated as existing entries.
    const base = makeBaseTheme();
    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          textStyles: { toString: { size: 12 } },
        }),
      'textStyles["toString"]',
    );
    const incompleteTablePatch: TableStylePatch = { valign: "center" };
    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          tableStyles: { constructor: incompleteTablePatch },
        }),
      'tableStyles["constructor"]',
    );

    let protoRoleErr: unknown;
    try {
      appendFallbackFonts(base, { toString: ["Noto Sans"] });
    } catch (err) {
      protoRoleErr = err;
    }
    expect(protoRoleErr).toBeInstanceOf(F10Error);
    if (isF10Error(protoRoleErr)) {
      expect(protoRoleErr.code).toBe("UNKNOWN_FONT_ROLE");
      expect(protoRoleErr.astPath).toBe('fonts["toString"]');
    }
  });

  it("skips undefined own entries for existing and non-existent roles without mutating base", () => {
    const base = makeBaseTheme();
    const baseSnapshot = structuredClone(base);
    const fallbacksWithUndefined: Record<string, readonly string[] | undefined> = {
      sans: undefined,
      serif: undefined,
      mono: ["Noto Sans Mono"],
    };

    const derived: unknown = Reflect.apply(appendFallbackFonts, undefined, [
      base,
      fallbacksWithUndefined,
    ]);
    expect(base).toEqual(baseSnapshot);
    expect(derived).toEqual({
      ...baseSnapshot,
      fonts: {
        sans: ["Instrument Sans"],
        mono: ["IBM Plex Mono", "Noto Sans Mono"],
      },
    });
  });
});
