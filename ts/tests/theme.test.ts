import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../src/errors.js";
import type { ChartThemeSpec, ThemeSpec } from "../src/spec.js";
import type { TableStylePatch } from "../src/theme.js";
import { appendFallbackFonts, extendTheme, theme } from "../src/theme.js";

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

function makeBaseThemeWithChart(): ThemeSpec {
  return extendTheme(makeBaseTheme(), { chart: makeChartTheme() });
}

describe("Scenario 3: ThemeSpec.chart creation, merging, clearing, and preservation", () => {
  it("deep-clones input.chart in theme(), normalizes -0, omits chart when absent, and strips unknown keys", () => {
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
      extraKey: "ignored",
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
    expect(Object.hasOwn(built.chart ?? {}, "extraKey")).toBe(false);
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
});
