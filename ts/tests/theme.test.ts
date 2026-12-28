import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../src/errors.js";
import type { ChartThemeSpec, ThemeSpec } from "../src/spec.js";
import type { TableStylePatch } from "../src/theme.js";
import { appendFallbackFonts, extendTheme, theme } from "../src/theme.js";
import { expectF10Error } from "./helpers/assertions.js";

function expectInvalidValueAt(fn: () => unknown, expectedAstPath: string): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(INVALID_VALUE), got ${String(caught)}`);
  }
  expect(caught.code).toBe("INVALID_VALUE");
  expect(caught.astPath).toBe(expectedAstPath);
  return caught;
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
      mono: ["JetBrains Mono"],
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

    const withExtraTextKey = {
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink", extra: 1 },
      },
    };
    const textExtraErr = expectInvalidValueAt(
      () => Reflect.apply(theme, undefined, [withExtraTextKey]),
      'textStyles["body"].extra',
    );
    expect(textExtraErr.message).toContain("(expected one of:");

    const withExtraTableKey = {
      colors: { ink: "#111827" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {
        basic: { cellPadding: 4, textStyle: "body", extra: 1 },
      },
    };
    const tableExtraErr = expectInvalidValueAt(
      () => Reflect.apply(theme, undefined, [withExtraTableKey]),
      'tableStyles["basic"].extra',
    );
    expect(tableExtraErr.message).toContain("(expected one of:");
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
      mono: ["JetBrains Mono"],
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
    expect(withCjk.fonts.mono).toEqual(["JetBrains Mono"]);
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
        '{"colors":{"__proto__":"#000000"},"fonts":{"__proto__":["JetBrains Mono"]},"textStyles":{"__proto__":{"size":12}},"tableStyles":{"__proto__":{"cellPadding":[2,4]}}}',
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
        mono: ["JetBrains Mono", "Noto Sans Mono"],
      },
    });
  });
});

function makeChartTheme(): ChartThemeSpec {
  return {
    fontRole: "sans",
    series: ["accent", "#0f766e", "#d97706"],
    actualColor: "accent",
    forecastColor: "#93c5fd",
    positiveColor: "#166534",
    negativeColor: "#991b1b",
    mutedBarColor: "#a1a1a1",
    axisColor: "ink",
    gridColor: "border",
    labelColor: "ink",
    mutedLabelColor: "#64748b",
    forecastZoneFill: "surface",
    legendCardFill: "bg",
    legendCardBorder: "border",
    calloutFill: "surface",
    referenceLineColor: "#dc2626",
    markerHaloColor: "bg",
    compactThresholds: { narrowWidth: 260, shortHeight: 150 },
    minPlotSize: { width: 80, height: 50 },
    typography: {
      regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
      compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
    },
  };
}

function makeSampleLineWidths() {
  return {
    regular: { primary: 2.2, secondary: 1.5, muted: 1.0 },
    compact: { primary: 1.7, secondary: 1.2, muted: 0.85 },
  };
}

function makeBaseThemeWithChart(): ThemeSpec {
  return extendTheme(makeBaseTheme(), { chart: makeChartTheme() });
}

describe("Scenario 3: ThemeSpec.chart creation, merging, clearing, and preservation", () => {
  it("deep-clones input.chart in theme(), normalizes -0, omits chart when absent, and rejects unknown chart keys", () => {
    const baseWithoutChart = makeBaseTheme();
    expect(Object.hasOwn(baseWithoutChart, "chart")).toBe(false);

    const seriesInput = ["accent", "#0f766e"];
    const compactThresholdsInput = { narrowWidth: 260, shortHeight: 150 };
    const minPlotSizeInput = { width: 80, height: 50 };
    const regularInput = { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: -0 };
    const compactInput = { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 };
    const chartInput = {
      fontRole: "sans",
      series: seriesInput,
      actualColor: "accent",
      forecastColor: "#93c5fd",
      positiveColor: "#166534",
      negativeColor: "#991b1b",
      mutedBarColor: "#a1a1a1",
      axisColor: "ink",
      gridColor: "border",
      labelColor: "ink",
      mutedLabelColor: "#64748b",
      forecastZoneFill: "surface",
      legendCardFill: "bg",
      legendCardBorder: "border",
      calloutFill: "surface",
      referenceLineColor: "#dc2626",
      markerHaloColor: "bg",
      compactThresholds: compactThresholdsInput,
      minPlotSize: minPlotSizeInput,
      typography: { regular: regularInput, compact: compactInput },
    };

    const built = theme({
      colors: {
        bg: "#ffffff",
        surface: "#f8fafc",
        ink: "#111827",
        accent: "#1d4ed8",
        border: "#cbd5e1",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      chart: chartInput,
    });

    // Mutate caller inputs after construction; output must stay immutable.
    seriesInput.push("#999999");
    compactThresholdsInput.narrowWidth = 999;
    minPlotSizeInput.width = 999;
    regularInput.tickSize = 99;
    compactInput.legendSize = 99;

    expect(built.chart).toBeDefined();
    expect(built.chart?.series).toEqual(["accent", "#0f766e"]);
    expect(built.chart?.compactThresholds).toEqual({ narrowWidth: 260, shortHeight: 150 });
    expect(built.chart?.minPlotSize).toEqual({ width: 80, height: 50 });
    expect(built.chart?.typography.regular).toEqual({
      tickSize: 8,
      axisLabelSize: 8.5,
      valueSize: 8,
      legendSize: 0,
    });
    expect(Object.is(built.chart?.typography.regular.legendSize, 0)).toBe(true);
    expect(built.chart?.typography.compact.legendSize).toBe(7);

    const chartExtraErr = expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: {
              bg: "#ffffff",
              surface: "#f8fafc",
              ink: "#111827",
              accent: "#1d4ed8",
              border: "#cbd5e1",
            },
            fonts: { sans: ["Instrument Sans"] },
            textStyles: {
              body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
            },
            chart: { ...chartInput, extraKey: "ignored" },
          },
        ]),
      "chart.extraKey",
    );
    expect(chartExtraErr.message).toContain("(expected one of:");
  });

  it("deep-merges partial chart patches, replaces series cleanly, preserves on undefined, and clears via null in extendTheme()", () => {
    const base = makeBaseThemeWithChart();
    const baseSnapshot = structuredClone(base);

    // 1. Partial deep merge (including nested compactThresholds, minPlotSize, typography.{regular,compact}, and series copy)
    const nextSeries = ["#38bdf8", "#34d399"];
    const dark = extendTheme(base, {
      colors: { bg: "#0f172a", surface: "#1e293b", ink: "#f8fafc", border: "#334155" },
      chart: {
        series: nextSeries,
        labelColor: "ink",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 240 },
        minPlotSize: { height: 48 },
        typography: {
          regular: { tickSize: 8.5 },
          compact: { legendSize: 6.5 },
        },
      },
    });

    nextSeries.push("#f43f5e");

    expect(base).toEqual(baseSnapshot);
    expect(dark.chart).toEqual({
      ...baseSnapshot.chart,
      series: ["#38bdf8", "#34d399"],
      labelColor: "ink",
      markerHaloColor: "bg",
      compactThresholds: { narrowWidth: 240, shortHeight: 150 },
      minPlotSize: { width: 80, height: 48 },
      typography: {
        regular: { tickSize: 8.5, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
        compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 6.5 },
      },
    });
    expect(dark.chart).not.toBe(base.chart);
    expect(dark.chart?.compactThresholds).not.toBe(base.chart?.compactThresholds);
    expect(dark.chart?.minPlotSize).not.toBe(base.chart?.minPlotSize);
    expect(dark.chart?.typography).not.toBe(base.chart?.typography);
    expect(dark.chart?.typography.regular).not.toBe(base.chart?.typography.regular);
    expect(dark.chart?.typography.compact).not.toBe(base.chart?.typography.compact);

    // 2. Omitted patch.chart preserves base.chart as a fresh deep clone.
    const untouched = extendTheme(base, { colors: { accent: "#2563eb" } });
    expect(untouched.chart).toEqual(base.chart);
    expect(untouched.chart).not.toBe(base.chart);
    expect(untouched.chart?.series).not.toBe(base.chart?.series);
    expect(untouched.chart?.typography.regular).not.toBe(base.chart?.typography.regular);

    // 3. chart: null clears chart immutably without mutating base.
    const cleared = extendTheme(base, { chart: null });
    expect(Object.hasOwn(cleared, "chart")).toBe(false);
    expect(cleared.chart).toBeUndefined();
    expect(base).toEqual(baseSnapshot);

    // Clearing chart on an already chartless base also leaves chart omitted.
    const clearedChartless = extendTheme(makeBaseTheme(), { chart: null });
    expect(Object.hasOwn(clearedChartless, "chart")).toBe(false);

    // 4. Adding a complete chart block to a chartless base succeeds.
    const added = extendTheme(makeBaseTheme(), { chart: makeChartTheme() });
    expect(added.chart).toEqual(makeChartTheme());
  });

  it("preserves ThemeSpec.chart immutably in appendFallbackFonts()", () => {
    const base = makeBaseThemeWithChart();
    const baseSnapshot = structuredClone(base);

    const withCjk = appendFallbackFonts(base, { sans: ["Test CJK"] });
    expect(base).toEqual(baseSnapshot);
    expect(withCjk.fonts.sans).toEqual(["Instrument Sans", "Test CJK"]);
    expect(withCjk.chart).toEqual(base.chart);
    expect(withCjk.chart).not.toBe(base.chart);
    expect(withCjk.chart?.series).not.toBe(base.chart?.series);
    expect(withCjk.chart?.compactThresholds).not.toBe(base.chart?.compactThresholds);
    expect(withCjk.chart?.minPlotSize).not.toBe(base.chart?.minPlotSize);
    expect(withCjk.chart?.typography.regular).not.toBe(base.chart?.typography.regular);
    expect(withCjk.chart?.typography.compact).not.toBe(base.chart?.typography.compact);
  });

  it("rejects chart: null in theme(), incomplete chart additions, null subfields, and non-finite f32 numbers with exact astPaths", () => {
    // chart: null is forbidden in theme().
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: { ink: "#111827" },
            fonts: { sans: ["Instrument Sans"] },
            textStyles: {
              body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
            },
            chart: null,
          },
        ]),
      "chart",
    );

    // Incomplete chart addition to a chartless base throws INVALID_VALUE at "chart".
    const chartless = makeBaseTheme();
    expectInvalidValueAt(
      () =>
        extendTheme(chartless, {
          chart: { fontRole: "sans", series: ["accent"] },
        }),
      "chart",
    );
    expectInvalidValueAt(
      () =>
        extendTheme(chartless, {
          chart: {
            ...makeChartTheme(),
            compactThresholds: { narrowWidth: 260 },
          },
        }),
      "chart",
    );
    expectInvalidValueAt(
      () =>
        extendTheme(chartless, {
          chart: {
            ...makeChartTheme(),
            typography: {
              regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8 },
              compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
            },
          },
        }),
      "chart",
    );

    // null on required subfields (both top-level and nested) throws INVALID_VALUE at exact chart.<field>.
    const withChart = makeBaseThemeWithChart();
    const topRequiredFields = [
      "fontRole",
      "series",
      "actualColor",
      "forecastColor",
      "positiveColor",
      "negativeColor",
      "mutedBarColor",
      "axisColor",
      "gridColor",
      "labelColor",
      "mutedLabelColor",
      "forecastZoneFill",
      "legendCardFill",
      "legendCardBorder",
      "calloutFill",
      "referenceLineColor",
      "markerHaloColor",
      "compactThresholds",
      "minPlotSize",
      "typography",
    ] as const;

    for (const field of topRequiredFields) {
      expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [withChart, { chart: { [field]: null } }]),
        `chart.${field}`,
      );
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: {
                bg: "#ffffff",
                surface: "#f8fafc",
                ink: "#111827",
                accent: "#1d4ed8",
                border: "#cbd5e1",
              },
              fonts: { sans: ["Instrument Sans"] },
              textStyles: {
                body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
              },
              chart: { ...makeChartTheme(), [field]: null },
            },
          ]),
        `chart.${field}`,
      );
    }

    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          withChart,
          { chart: { compactThresholds: { narrowWidth: null } } },
        ]),
      "chart.compactThresholds.narrowWidth",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          withChart,
          { chart: { minPlotSize: { height: null } } },
        ]),
      "chart.minPlotSize.height",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          withChart,
          { chart: { typography: { regular: null } } },
        ]),
      "chart.typography.regular",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          withChart,
          { chart: { typography: { compact: { legendSize: null } } } },
        ]),
      "chart.typography.compact.legendSize",
    );

    // NaN / ±Infinity / 1e39 across all 12 chart theme numeric fields fail with exact astPath.
    const badValues = [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 1e39];
    const numericPatches: readonly (readonly [string, (v: number) => unknown])[] = [
      ["chart.compactThresholds.narrowWidth", (v) => ({ compactThresholds: { narrowWidth: v } })],
      ["chart.compactThresholds.shortHeight", (v) => ({ compactThresholds: { shortHeight: v } })],
      ["chart.minPlotSize.width", (v) => ({ minPlotSize: { width: v } })],
      ["chart.minPlotSize.height", (v) => ({ minPlotSize: { height: v } })],
      ["chart.typography.regular.tickSize", (v) => ({ typography: { regular: { tickSize: v } } })],
      [
        "chart.typography.regular.axisLabelSize",
        (v) => ({ typography: { regular: { axisLabelSize: v } } }),
      ],
      [
        "chart.typography.regular.valueSize",
        (v) => ({ typography: { regular: { valueSize: v } } }),
      ],
      [
        "chart.typography.regular.legendSize",
        (v) => ({ typography: { regular: { legendSize: v } } }),
      ],
      ["chart.typography.compact.tickSize", (v) => ({ typography: { compact: { tickSize: v } } })],
      [
        "chart.typography.compact.axisLabelSize",
        (v) => ({ typography: { compact: { axisLabelSize: v } } }),
      ],
      [
        "chart.typography.compact.valueSize",
        (v) => ({ typography: { compact: { valueSize: v } } }),
      ],
      [
        "chart.typography.compact.legendSize",
        (v) => ({ typography: { compact: { legendSize: v } } }),
      ],
    ];

    for (const [expectedPath, makePatch] of numericPatches) {
      for (const bad of badValues) {
        expectInvalidValueAt(
          () => Reflect.apply(extendTheme, undefined, [withChart, { chart: makePatch(bad) }]),
          expectedPath,
        );
      }
    }
  });

  it("requires positiveColor, negativeColor, and mutedBarColor in theme() and chartless extendTheme() and patches them on existing chart bases (C02 Scenario 1)", () => {
    const chartless = makeBaseTheme();
    for (const slot of ["positiveColor", "negativeColor", "mutedBarColor"] as const) {
      const incomplete: Record<string, unknown> = { ...makeChartTheme() };
      Reflect.deleteProperty(incomplete, slot);

      const themeErr = expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: chartless.colors,
              fonts: chartless.fonts,
              textStyles: chartless.textStyles,
              chart: incomplete,
            },
          ]),
        "chart",
      );
      expect(themeErr.message).toContain(slot);

      const extendErr = expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [chartless, { chart: incomplete }]),
        "chart",
      );
      expect(extendErr.message).toContain(slot);
    }

    const base = makeBaseThemeWithChart();
    const chartKeys = Object.keys(base.chart ?? {});
    const forecastIdx = chartKeys.indexOf("forecastColor");
    expect(chartKeys.slice(forecastIdx, forecastIdx + 4)).toEqual([
      "forecastColor",
      "positiveColor",
      "negativeColor",
      "mutedBarColor",
    ]);

    const patched = extendTheme(base, {
      chart: {
        positiveColor: "#22c55e",
        negativeColor: "#ef4444",
        mutedBarColor: "#737373",
      },
    });
    expect(patched.chart?.positiveColor).toBe("#22c55e");
    expect(patched.chart?.negativeColor).toBe("#ef4444");
    expect(patched.chart?.mutedBarColor).toBe("#737373");
    expect(base.chart?.positiveColor).toBe("#166534");
  });

  it("supports optional chart.lineWidths in theme(), extendTheme() merge/reset/completeness, and appendFallbackFonts()", () => {
    // 1. Omitted lineWidths stays omitted in theme() and extendTheme().
    const baseWithoutLw = makeBaseThemeWithChart();
    expect(baseWithoutLw.chart).toBeDefined();
    expect(Object.hasOwn(baseWithoutLw.chart ?? {}, "lineWidths")).toBe(false);
    const touchedWithoutLw = extendTheme(baseWithoutLw, { chart: { labelColor: "ink" } });
    expect(Object.hasOwn(touchedWithoutLw.chart ?? {}, "lineWidths")).toBe(false);

    // 2. theme() with all 6 lineWidths deep-clones immutably and normalizes -0 -> +0.
    const regularInput = { primary: 2.2, secondary: 1.5, muted: -0 };
    const compactInput = { primary: 1.7, secondary: 1.2, muted: 0.85 };
    const built = theme({
      colors: {
        bg: "#ffffff",
        surface: "#f8fafc",
        ink: "#111827",
        accent: "#1d4ed8",
        border: "#cbd5e1",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      chart: {
        ...makeChartTheme(),
        lineWidths: { regular: regularInput, compact: compactInput },
      },
    });
    regularInput.primary = 99;
    compactInput.muted = 99;
    expect(built.chart?.lineWidths).toEqual({
      regular: { primary: 2.2, secondary: 1.5, muted: 0 },
      compact: { primary: 1.7, secondary: 1.2, muted: 0.85 },
    });
    expect(Object.is(built.chart?.lineWidths?.regular.muted, 0)).toBe(true);

    // 3. Introducing complete 6-field lineWidths onto a theme without lineWidths succeeds.
    const introduced = extendTheme(baseWithoutLw, {
      chart: { lineWidths: makeSampleLineWidths() },
    });
    expect(introduced.chart?.lineWidths).toEqual(makeSampleLineWidths());
    expect(Object.hasOwn(baseWithoutLw.chart ?? {}, "lineWidths")).toBe(false);

    // 4. Partial merge onto a base that has lineWidths merges only patched tiers immutably.
    const baseWithLw = introduced;
    const baseWithLwSnapshot = structuredClone(baseWithLw);
    const merged = extendTheme(baseWithLw, {
      chart: {
        lineWidths: {
          regular: { primary: 3.5 },
          compact: { muted: 0.7 },
        },
      },
    });
    expect(baseWithLw).toEqual(baseWithLwSnapshot);
    expect(merged.chart?.lineWidths).toEqual({
      regular: { primary: 3.5, secondary: 1.5, muted: 1.0 },
      compact: { primary: 1.7, secondary: 1.2, muted: 0.7 },
    });
    expect(merged.chart?.lineWidths).not.toBe(baseWithLw.chart?.lineWidths);
    expect(merged.chart?.lineWidths?.regular).not.toBe(baseWithLw.chart?.lineWidths?.regular);
    expect(merged.chart?.lineWidths?.compact).not.toBe(baseWithLw.chart?.lineWidths?.compact);

    // 5. Omitting patch.chart or patch.chart.lineWidths preserves lineWidths as a fresh clone.
    const preservedA = extendTheme(baseWithLw, { colors: { accent: "#2563eb" } });
    expect(preservedA.chart?.lineWidths).toEqual(baseWithLw.chart?.lineWidths);
    expect(preservedA.chart?.lineWidths).not.toBe(baseWithLw.chart?.lineWidths);
    expect(preservedA.chart?.lineWidths?.regular).not.toBe(baseWithLw.chart?.lineWidths?.regular);

    const preservedB = extendTheme(baseWithLw, { chart: { labelColor: "ink" } });
    expect(preservedB.chart?.lineWidths).toEqual(baseWithLw.chart?.lineWidths);
    expect(preservedB.chart?.lineWidths).not.toBe(baseWithLw.chart?.lineWidths);

    const preservedCjk = appendFallbackFonts(baseWithLw, { sans: ["Test CJK"] });
    expect(preservedCjk.chart?.lineWidths).toEqual(baseWithLw.chart?.lineWidths);
    expect(preservedCjk.chart?.lineWidths).not.toBe(baseWithLw.chart?.lineWidths);
    expect(preservedCjk.chart?.lineWidths?.compact).not.toBe(baseWithLw.chart?.lineWidths?.compact);

    // 6. lineWidths: null resets/deletes lineWidths in extendTheme(), without mutating base.
    const reset = extendTheme(baseWithLw, { chart: { lineWidths: null } });
    expect(Object.hasOwn(reset.chart ?? {}, "lineWidths")).toBe(false);
    expect(reset.chart?.lineWidths).toBeUndefined();
    expect(baseWithLw).toEqual(baseWithLwSnapshot);

    const resetAlreadyOmitted = extendTheme(baseWithoutLw, { chart: { lineWidths: null } });
    expect(Object.hasOwn(resetAlreadyOmitted.chart ?? {}, "lineWidths")).toBe(false);

    const addedWithNullReset = extendTheme(makeBaseTheme(), {
      chart: { ...makeChartTheme(), lineWidths: null },
    });
    expect(Object.hasOwn(addedWithNullReset.chart ?? {}, "lineWidths")).toBe(false);

    // 7. Rejects lineWidths: null in theme().
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: baseWithoutLw.colors,
            fonts: baseWithoutLw.fonts,
            textStyles: baseWithoutLw.textStyles,
            chart: { ...makeChartTheme(), lineWidths: null },
          },
        ]),
      "chart.lineWidths",
    );

    // 8. Rejects partial lineWidths when base omits lineWidths (both in theme() and extendTheme()).
    for (const partial of [
      {},
      { regular: { primary: 2.0, secondary: 1.4, muted: 0.95 } },
      {
        regular: { primary: 2.0, secondary: 1.4 },
        compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
      },
      {
        regular: { primary: 2.0, secondary: 1.4, muted: 0.95 },
        compact: { primary: 1.6 },
      },
    ]) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: baseWithoutLw.colors,
              fonts: baseWithoutLw.fonts,
              textStyles: baseWithoutLw.textStyles,
              chart: { ...makeChartTheme(), lineWidths: partial },
            },
          ]),
        "chart.lineWidths",
      );
      expectInvalidValueAt(
        () =>
          Reflect.apply(extendTheme, undefined, [
            baseWithoutLw,
            { chart: { lineWidths: partial } },
          ]),
        "chart.lineWidths",
      );
    }

    // 9. Rejects unknown keys and null/non-object subfields with exact astPaths.
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          baseWithLw,
          { chart: { lineWidths: { extra: 1 } } },
        ]),
      "chart.lineWidths.extra",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          baseWithLw,
          { chart: { lineWidths: { regular: { extra: 1 } } } },
        ]),
      "chart.lineWidths.regular.extra",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          baseWithLw,
          { chart: { lineWidths: { compact: { extra: 1 } } } },
        ]),
      "chart.lineWidths.compact.extra",
    );
    expectInvalidValueAt(
      () => Reflect.apply(extendTheme, undefined, [baseWithLw, { chart: { lineWidths: 2 } }]),
      "chart.lineWidths",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          baseWithLw,
          { chart: { lineWidths: { regular: null } } },
        ]),
      "chart.lineWidths.regular",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          baseWithLw,
          { chart: { lineWidths: { compact: null } } },
        ]),
      "chart.lineWidths.compact",
    );

    // 10. Rejects null and non-finite / f32-overflow numbers on all 6 lineWidths leaf fields.
    const lwLeafPaths: readonly (readonly [string, (v: unknown) => unknown])[] = [
      ["chart.lineWidths.regular.primary", (v) => ({ lineWidths: { regular: { primary: v } } })],
      [
        "chart.lineWidths.regular.secondary",
        (v) => ({ lineWidths: { regular: { secondary: v } } }),
      ],
      ["chart.lineWidths.regular.muted", (v) => ({ lineWidths: { regular: { muted: v } } })],
      ["chart.lineWidths.compact.primary", (v) => ({ lineWidths: { compact: { primary: v } } })],
      [
        "chart.lineWidths.compact.secondary",
        (v) => ({ lineWidths: { compact: { secondary: v } } }),
      ],
      ["chart.lineWidths.compact.muted", (v) => ({ lineWidths: { compact: { muted: v } } })],
    ];
    for (const [expectedPath, makePatch] of lwLeafPaths) {
      for (const bad of [
        null,
        Number.NaN,
        Number.POSITIVE_INFINITY,
        Number.NEGATIVE_INFINITY,
        1e39,
      ]) {
        expectInvalidValueAt(
          () => Reflect.apply(extendTheme, undefined, [baseWithLw, { chart: makePatch(bad) }]),
          expectedPath,
        );
      }
    }
  });
});

function expectF10ErrorAt(
  fn: () => unknown,
  expectedCode: F10Error["code"],
  expectedAstPath: string,
): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err) {
    caught = err;
  }
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(${expectedCode}), got ${String(caught)}`);
  }
  expect(caught.code).toBe(expectedCode);
  expect(caught.astPath).toBe(expectedAstPath);
  return caught;
}

describe("extendTheme style cloning/inheritance (`extends`)", () => {
  it("clones base, forward-chained siblings, patched parents, and rebases existing keys while preserving key order and deep-clone isolation (Scenario 3)", () => {
    const base = extendTheme(makeBaseTheme(), {
      tableStyles: {
        financial: {
          totalFill: {
            type: "linearGradient",
            start: { x: 0, y: 0 },
            end: { x: 1, y: 0 },
            stops: [
              { offset: 0, color: "bg" },
              { offset: 1, color: "surface" },
            ],
          },
        },
      },
    });
    const baseSnapshot = structuredClone(base);

    let extendsGetterReads = 0;
    const getterChild = {
      get extends(): string {
        extendsGetterReads += 1;
        return "mid";
      },
      italic: true,
    };

    const extended = extendTheme(base, {
      textStyles: {
        // Forward-reference chain: zeta -> mid -> body (which is also patched later in the object)
        zeta: getterChild,
        mid: { extends: "body", size: 8.5, strongColor: null },
        // Explicit rebase of existing base key `tableHeader` onto post-patch `body`
        tableHeader: { extends: "body", color: "accent", linkUnderline: null },
        // Modify base `body` after dependents appear in key order
        body: { leading: 15, strongWeight: null },
        // Undefined sibling falls back to base key (no error)
        cloneFromExplicitUndefined: { extends: "body", tnum: true },
        // Explicit `extends: undefined` behaves as omitted on new/existing entries
        fresh: {
          extends: undefined,
          fontRole: "mono",
          size: 8,
          weight: 500,
          leading: 10,
          color: "ink",
        },
      },
      tableStyles: {
        compactChild: {
          extends: "compactMid",
          rowRule: null,
        },
        compactMid: {
          extends: "financial",
          cellPadding: [2, 4],
          stripeFill: null,
        },
        financial: {
          headerPadding: [3, 5],
        },
      },
    });

    expect(extendsGetterReads).toBe(1);
    expect(base).toEqual(baseSnapshot);

    // Deterministic key order: base keys updated in place, new patch keys in Object.keys(patch) order.
    expect(Object.keys(extended.textStyles)).toEqual([
      "body",
      "tableHeader",
      "zeta",
      "mid",
      "cloneFromExplicitUndefined",
      "fresh",
    ]);
    expect(Object.keys(extended.tableStyles)).toEqual(["financial", "compactChild", "compactMid"]);

    // `extends` is never emitted on canonical output styles.
    for (const style of Object.values(extended.textStyles)) {
      expect(Object.hasOwn(style, "extends")).toBe(false);
    }
    for (const style of Object.values(extended.tableStyles)) {
      expect(Object.hasOwn(style, "extends")).toBe(false);
    }

    // Post-patch `body` cleared `strongWeight` and raised `leading` to 15.
    expect(extended.textStyles.body).toEqual({
      fontRole: "sans",
      size: 10,
      weight: 400,
      leading: 15,
      color: "ink",
      strongColor: "accent",
      linkColor: "accent",
      linkUnderline: true,
      tnum: false,
    });
    // `mid` inherited post-patch `body` (leading 15, no strongWeight), overrode size, cleared strongColor.
    expect(extended.textStyles.mid).toEqual({
      fontRole: "sans",
      size: 8.5,
      weight: 400,
      leading: 15,
      color: "ink",
      linkColor: "accent",
      linkUnderline: true,
      tnum: false,
    });
    // `zeta` inherited post-patch `mid` + italic: true.
    expect(extended.textStyles.zeta).toEqual({
      fontRole: "sans",
      size: 8.5,
      weight: 400,
      italic: true,
      leading: 15,
      color: "ink",
      linkColor: "accent",
      linkUnderline: true,
      tnum: false,
    });
    // `tableHeader` rebased onto post-patch `body` rather than keeping base.tableHeader's 9/12/600.
    expect(extended.textStyles.tableHeader).toEqual({
      fontRole: "sans",
      size: 10,
      weight: 400,
      leading: 15,
      color: "accent",
      strongColor: "accent",
      linkColor: "accent",
      tnum: false,
    });

    // `tableStyles` inherited patched `financial.headerPadding`, overrides, and `null` clears.
    const fin = extended.tableStyles.financial;
    const midTbl = extended.tableStyles.compactMid;
    const childTbl = extended.tableStyles.compactChild;
    expect(midTbl?.headerPadding).toEqual({ top: 3, right: 5, bottom: 3, left: 5 });
    expect(midTbl?.cellPadding).toEqual({ top: 2, right: 4, bottom: 2, left: 4 });
    expect(Object.hasOwn(midTbl ?? {}, "stripeFill")).toBe(false);
    expect(midTbl?.rowRule).toEqual({ type: "dotted", weight: 0.5, color: "border" });
    expect(childTbl?.headerPadding).toEqual({ top: 3, right: 5, bottom: 3, left: 5 });
    expect(childTbl?.cellPadding).toEqual({ top: 2, right: 4, bottom: 2, left: 4 });
    expect(Object.hasOwn(childTbl ?? {}, "stripeFill")).toBe(false);
    expect(Object.hasOwn(childTbl ?? {}, "rowRule")).toBe(false);
    expect(childTbl?.totalBottom).toEqual({ type: "double", weight: 0.75, gap: 1.5, color: "ink" });

    // Deep-clone isolation: nested edges, borders, and linearGradient fills/stops do not alias.
    expect(childTbl?.cellPadding).not.toBe(midTbl?.cellPadding);
    expect(childTbl?.headerPadding).not.toBe(midTbl?.headerPadding);
    expect(midTbl?.headerPadding).not.toBe(fin?.headerPadding);
    expect(childTbl?.headerBottom).not.toBe(midTbl?.headerBottom);
    expect(childTbl?.totalBottom).not.toBe(base.tableStyles.financial?.totalBottom);
    expect(childTbl?.totalFill).not.toBe(midTbl?.totalFill);
    expect(midTbl?.totalFill).not.toBe(base.tableStyles.financial?.totalFill);
    if (
      childTbl?.totalFill?.type === "linearGradient" &&
      midTbl?.totalFill?.type === "linearGradient"
    ) {
      expect(childTbl.totalFill.stops).not.toBe(midTbl.totalFill.stops);
      expect(childTbl.totalFill.stops[0]).not.toBe(midTbl.totalFill.stops[0]);
    } else {
      expect.unreachable("expected linearGradient totalFill");
    }

    // Sibling explicitly set to `undefined` falls back to `base` key instead of blocking resolution.
    const withUndefinedParent: unknown = Reflect.apply(extendTheme, undefined, [
      base,
      {
        textStyles: {
          derived: { extends: "body", size: 11 },
          body: undefined,
        },
      },
    ]);
    expect(typeof withUndefinedParent === "object" && withUndefinedParent !== null).toBe(true);
    if (typeof withUndefinedParent === "object" && withUndefinedParent !== null) {
      const styles: unknown = Reflect.get(withUndefinedParent, "textStyles");
      expect(typeof styles === "object" && styles !== null).toBe(true);
      if (typeof styles === "object" && styles !== null) {
        const derived: unknown = Reflect.get(styles, "derived");
        expect(derived).toMatchObject({ size: 11, leading: 14 });
      }
    }
  });

  it("handles own `__proto__` style key safely without polluting Object.prototype", () => {
    const base = makeBaseTheme();
    const patchTextStyles: Record<string, unknown> = {};
    Object.defineProperty(patchTextStyles, "__proto__", {
      value: { extends: "body", size: 9 },
      enumerable: true,
      configurable: true,
      writable: true,
    });
    patchTextStyles["child"] = { extends: "__proto__", italic: true };

    const out: unknown = Reflect.apply(extendTheme, undefined, [
      base,
      { textStyles: patchTextStyles },
    ]);
    expect(typeof out === "object" && out !== null).toBe(true);
    if (typeof out === "object" && out !== null) {
      const styles: unknown = Reflect.get(out, "textStyles");
      expect(typeof styles === "object" && styles !== null).toBe(true);
      if (typeof styles === "object" && styles !== null) {
        expect(Object.getPrototypeOf(styles)).toBe(Object.prototype);
        expect(Object.hasOwn(styles, "__proto__")).toBe(true);
        expect(Reflect.get(styles, "child")).toMatchObject({ size: 9, italic: true });
      }
    }
  });

  it("rejects missing targets (including prototype names), cycles, malformed `extends`, and non-record style entries (Scenario 4)", () => {
    const base = makeBaseTheme();

    // Missing targets (including Object.prototype property names)
    for (const target of ["ghost", "toString", "constructor", "__proto__"]) {
      expectF10ErrorAt(
        () => extendTheme(base, { textStyles: { derived: { extends: target } } }),
        "UNKNOWN_TEXT_STYLE",
        'textStyles["derived"].extends',
      );
      expectF10ErrorAt(
        () => extendTheme(base, { tableStyles: { derived: { extends: target } } }),
        "UNKNOWN_TABLE_STYLE",
        'tableStyles["derived"].extends',
      );
    }

    // Self-cycles (both new key and existing base key)
    expectInvalidValueAt(
      () => extendTheme(base, { textStyles: { a: { extends: "a" } } }),
      'textStyles["a"].extends',
    );
    expectInvalidValueAt(
      () => extendTheme(base, { textStyles: { body: { extends: "body", size: 12 } } }),
      'textStyles["body"].extends',
    );
    expectInvalidValueAt(
      () => extendTheme(base, { tableStyles: { t: { extends: "t" } } }),
      'tableStyles["t"].extends',
    );
    expectInvalidValueAt(
      () => extendTheme(base, { tableStyles: { financial: { extends: "financial" } } }),
      'tableStyles["financial"].extends',
    );

    // Multi-hop cycles report back-edge entry closing the cycle.
    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          textStyles: {
            a: { extends: "b" },
            b: { extends: "a" },
          },
        }),
      'textStyles["b"].extends',
    );
    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          textStyles: {
            a: { extends: "b" },
            b: { extends: "c" },
            c: { extends: "a" },
          },
        }),
      'textStyles["c"].extends',
    );
    expectInvalidValueAt(
      () =>
        extendTheme(base, {
          tableStyles: {
            a: { extends: "b" },
            b: { extends: "a" },
          },
        }),
      'tableStyles["b"].extends',
    );

    // Malformed `extends` values (null, empty, whitespace, non-strings)
    for (const badExtends of [null, "", "   ", "\t\n", 42, true, {}, []]) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(extendTheme, undefined, [
            base,
            { textStyles: { x: { extends: badExtends } } },
          ]),
        'textStyles["x"].extends',
      );
      expectInvalidValueAt(
        () =>
          Reflect.apply(extendTheme, undefined, [
            base,
            { tableStyles: { x: { extends: badExtends } } },
          ]),
        'tableStyles["x"].extends',
      );
    }

    // Non-record style entries rejected symmetrically in both theme() and extendTheme().
    for (const badEntry of [null, 123, "body", true, []]) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: base.colors,
              fonts: base.fonts,
              textStyles: { bad: badEntry },
            },
          ]),
        'textStyles["bad"]',
      );
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: base.colors,
              fonts: base.fonts,
              textStyles: base.textStyles,
              tableStyles: { bad: badEntry },
            },
          ]),
        'tableStyles["bad"]',
      );
      expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [base, { textStyles: { bad: badEntry } }]),
        'textStyles["bad"]',
      );
      expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [base, { tableStyles: { bad: badEntry } }]),
        'tableStyles["bad"]',
      );
    }

    // Extending a non-record sibling fails at the sibling entry's path.
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          base,
          { textStyles: { child: { extends: "parent" }, parent: null } },
        ]),
      'textStyles["parent"]',
    );
  });

  it("rejects non-array font stacks in theme(), extendTheme(), and appendFallbackFonts() without string-splitting", () => {
    const base = makeBaseTheme();

    for (const badStack of ["Newsreader", 42, {}, null]) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: base.colors,
              fonts: { sans: badStack },
              textStyles: base.textStyles,
            },
          ]),
        'fonts["sans"]',
      );
      expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [base, { fonts: { sans: badStack } }]),
        'fonts["sans"]',
      );
      expectInvalidValueAt(
        () => Reflect.apply(appendFallbackFonts, undefined, [base, { sans: badStack }]),
        'fonts["sans"]',
      );
    }
  });

  it("enforces strict unknown-key rejection, extends splits, and plain-object guards across theme(), extendTheme(), and appendFallbackFonts()", () => {
    const base = makeBaseThemeWithChart();

    // Top-level non-object calls omit astPath (`undefined`).
    for (const bad of [null, undefined, 42, "bad", []]) {
      const topLevelCalls: readonly (() => unknown)[] = [
        (): unknown => Reflect.apply(theme, undefined, [bad]),
        (): unknown => Reflect.apply(extendTheme, undefined, [bad, {}]),
        (): unknown => Reflect.apply(extendTheme, undefined, [base, bad]),
        (): unknown => Reflect.apply(appendFallbackFonts, undefined, [bad, {}]),
        (): unknown => Reflect.apply(appendFallbackFonts, undefined, [base, bad]),
      ];
      for (const call of topLevelCalls) {
        const err = expectF10Error(call, "INVALID_VALUE");
        expect(Object.hasOwn(err, "astPath")).toBe(false);
      }
    }

    // Top-level unknown keys (including undefined-valued) on theme() and extendTheme().
    const themeExtraErr = expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          { colors: {}, fonts: {}, textStyles: {}, tableStyles: {}, extra: 1 },
        ]),
      "extra",
    );
    expect(themeExtraErr.message).toContain("(expected one of:");
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          { colors: {}, fonts: {}, textStyles: {}, tableStyles: {}, extra: undefined },
        ]),
      "extra",
    );
    expectInvalidValueAt(
      () => Reflect.apply(extendTheme, undefined, [base, { extra: 1 }]),
      "extra",
    );

    // `extends` is forbidden in theme() and extendTheme() base, allowed only in extendTheme() patches.
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: base.colors,
            fonts: base.fonts,
            textStyles: {
              body: {
                fontRole: "sans",
                size: 10,
                weight: 400,
                leading: 14,
                color: "ink",
                extends: "base",
              },
            },
          },
        ]),
      'textStyles["body"].extends',
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: base.colors,
            fonts: base.fonts,
            textStyles: base.textStyles,
            tableStyles: {
              basic: { cellPadding: 4, textStyle: "body", extends: "other" },
            },
          },
        ]),
      'tableStyles["basic"].extends',
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          {
            ...base,
            textStyles: {
              ...base.textStyles,
              body: { ...base.textStyles.body, extends: "base" },
            },
          },
          {},
        ]),
      'textStyles["body"].extends',
    );
    expectInvalidValueAt(
      () => Reflect.apply(extendTheme, undefined, [base, { textStyles: { body: { extra: 1 } } }]),
      'textStyles["body"].extra',
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [base, { tableStyles: { financial: { extra: 1 } } }]),
      'tableStyles["financial"].extra',
    );

    // Nested chart theme / patch sub-objects and table borders reject unknown keys.
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          base,
          { chart: { compactThresholds: { extra: 1 } } },
        ]),
      "chart.compactThresholds.extra",
    );
    expectInvalidValueAt(
      () => Reflect.apply(extendTheme, undefined, [base, { chart: { minPlotSize: { extra: 1 } } }]),
      "chart.minPlotSize.extra",
    );
    expectInvalidValueAt(
      () => Reflect.apply(extendTheme, undefined, [base, { chart: { typography: { extra: 1 } } }]),
      "chart.typography.extra",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          base,
          { chart: { typography: { regular: { titleSize: 12 } } } },
        ]),
      "chart.typography.regular.titleSize",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(extendTheme, undefined, [
          base,
          { chart: { typography: { compact: { extra: undefined } } } },
        ]),
      "chart.typography.compact.extra",
    );
    expectInvalidValueAt(
      () =>
        Reflect.apply(theme, undefined, [
          {
            colors: base.colors,
            fonts: base.fonts,
            textStyles: base.textStyles,
            tableStyles: {
              basic: {
                cellPadding: 4,
                textStyle: "body",
                bottomRule: { type: "solid", weight: 1, color: "ink", extra: 1 },
              },
            },
          },
        ]),
      'tableStyles["basic"].bottomRule.extra',
    );

    // Missing / non-object nested theme maps fail with exact field astPath, never TypeError.
    for (const mapKey of ["colors", "fonts", "textStyles", "tableStyles"] as const) {
      expectInvalidValueAt(
        () =>
          Reflect.apply(theme, undefined, [
            {
              colors: base.colors,
              fonts: base.fonts,
              textStyles: base.textStyles,
              tableStyles: base.tableStyles,
              [mapKey]: null,
            },
          ]),
        mapKey,
      );
      expectInvalidValueAt(
        () => Reflect.apply(extendTheme, undefined, [base, { [mapKey]: null }]),
        mapKey,
      );
    }
  });
});
