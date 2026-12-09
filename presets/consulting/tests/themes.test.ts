import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { document, isF10Error, page, span, stack, text } from "f10-engine";
import type { ErrorCode, F10Error, ThemeSpec } from "f10-engine";
import { compile } from "f10-engine/node";

import type { ConsultingTableStyle, ConsultingTextStyle } from "../src/index.js";
import {
  CONSULTING_COLOR_TOKENS,
  CONSULTING_DARK_16X9,
  CONSULTING_DARK_4X5,
  CONSULTING_DARK_COLORS,
  CONSULTING_FORMATS,
  CONSULTING_LIGHT_16X9,
  CONSULTING_LIGHT_4X5,
  CONSULTING_LIGHT_COLORS,
  CONSULTING_TABLE_STYLES,
  CONSULTING_TEXT_STYLES,
  consultingThemes,
  createConsulting,
  resolveFormatProfile,
} from "../src/index.js";
import { parseThemeJson } from "../src/themes.js";

const PRESET_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = resolve(PRESET_ROOT, "../..");
const SRC_THEMES_DIR = resolve(PRESET_ROOT, "src/themes");
const DIST_THEMES_DIR = resolve(REPO_ROOT, "dist/presets/consulting/themes");

function stripThemeColors(spec: ThemeSpec) {
  return {
    fonts: spec.fonts,
    textStyles: spec.textStyles,
    tableStyles: spec.tableStyles,
    chart: spec.chart,
  };
}

function readRawJson(dir: string, filename: string): unknown {
  return JSON.parse(readFileSync(resolve(dir, filename), "utf8"));
}

function srgbRelativeLuminance(hex: string): number {
  const channel = (start: number): number => {
    const s = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

function hexContrastRatio(a: string, b: string): number {
  const la = srgbRelativeLuminance(a);
  const lb = srgbRelativeLuminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

function expectF10Error(fn: () => unknown, code: ErrorCode, astPath?: string): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(isF10Error(caught)).toBe(true);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(${code}), got ${String(caught)}`);
  }
  expect(caught.code).toBe(code);
  if (astPath !== undefined) {
    expect(caught.astPath).toBe(astPath);
  }
  return caught;
}

describe("consulting canonical themes, style tokens, and format profiles (Scenarios 2 & 3)", () => {
  const themeCases: readonly (readonly [string, ThemeSpec, "16:9" | "4:5", "light" | "dark"])[] = [
    ["consulting-16x9-light.json", CONSULTING_LIGHT_16X9, "16:9", "light"],
    ["consulting-16x9-dark.json", CONSULTING_DARK_16X9, "16:9", "dark"],
    ["consulting-4x5-light.json", CONSULTING_LIGHT_4X5, "4:5", "light"],
    ["consulting-4x5-dark.json", CONSULTING_DARK_4X5, "4:5", "dark"],
  ];

  it("deep-equals raw src and emitted dist theme JSON files and deep-freezes constants", () => {
    for (const [filename, exported] of themeCases) {
      const rawSrc = readRawJson(SRC_THEMES_DIR, filename);
      const rawDist = readRawJson(DIST_THEMES_DIR, filename);
      expect(exported).toStrictEqual(rawSrc);
      expect(JSON.stringify(exported)).toBe(JSON.stringify(rawSrc));
      expect(rawDist).toStrictEqual(rawSrc);
      expect(JSON.stringify(rawDist)).toBe(JSON.stringify(rawSrc));
      expect(Object.isFrozen(exported)).toBe(true);
      expect(Object.isFrozen(exported.colors)).toBe(true);
      expect(Object.isFrozen(exported.fonts)).toBe(true);
      expect(Object.isFrozen(exported.textStyles)).toBe(true);
      expect(Object.isFrozen(exported.tableStyles)).toBe(true);
      expect(Object.isFrozen(exported.chart)).toBe(true);
    }
  });

  it("exposes exactly 26 semantic color tokens, 40 textStyles, 2 tableStyles, and chart tokens", () => {
    const sampleTextStyle: ConsultingTextStyle = "kpiDelta";
    const sampleTableStyle: ConsultingTableStyle = "regular";
    expect(sampleTextStyle).toBe("kpiDelta");
    expect(sampleTableStyle).toBe("regular");

    expect(CONSULTING_COLOR_TOKENS).toHaveLength(26);
    expect(Object.keys(CONSULTING_LIGHT_COLORS)).toStrictEqual([...CONSULTING_COLOR_TOKENS]);
    expect(Object.keys(CONSULTING_DARK_COLORS)).toStrictEqual([...CONSULTING_COLOR_TOKENS]);
    expect(Object.isFrozen(CONSULTING_COLOR_TOKENS)).toBe(true);
    expect(Object.isFrozen(CONSULTING_LIGHT_COLORS)).toBe(true);
    expect(Object.isFrozen(CONSULTING_DARK_COLORS)).toBe(true);

    expect(CONSULTING_TEXT_STYLES).toHaveLength(40);
    expect(Object.isFrozen(CONSULTING_TEXT_STYLES)).toBe(true);
    expect(CONSULTING_TEXT_STYLES.indexOf("kpiDelta")).toBe(
      CONSULTING_TEXT_STYLES.indexOf("kpiValue") + 1,
    );
    expect(CONSULTING_TABLE_STYLES).toStrictEqual(["regular", "schedule"]);
    expect(Object.isFrozen(CONSULTING_TABLE_STYLES)).toBe(true);

    expect(CONSULTING_DARK_COLORS.canvas).toBe("#171717");
    expect(CONSULTING_DARK_COLORS.surface).toBe("#262626");
    expect(CONSULTING_DARK_COLORS.cardFill).toBe("#1F1F1F");
    expect(CONSULTING_DARK_COLORS.primary).toBe("#6BA8E5");
    expect(CONSULTING_DARK_COLORS.positive).toBe("#3FB6A8");
    expect(CONSULTING_DARK_COLORS.forecast).toBe("#3FB6A8");
    expect(CONSULTING_DARK_COLORS.actual).toBe("#4B88C9");
    expect(CONSULTING_DARK_COLORS.series1).toBe("#4B88C9");
    expect(CONSULTING_DARK_COLORS.series2).toBe("#95C7F5");
    expect(CONSULTING_DARK_COLORS.series3).toBe("#D2E6FA");
    expect(CONSULTING_DARK_COLORS.series4).toBe("#3FB6A8");
    expect(CONSULTING_DARK_COLORS.series5).toBe("#737373");

    expect(
      hexContrastRatio(CONSULTING_DARK_COLORS.series1, CONSULTING_DARK_COLORS.series2),
    ).toBeGreaterThanOrEqual(2.0);
    expect(
      hexContrastRatio(CONSULTING_DARK_COLORS.actual, CONSULTING_DARK_COLORS.forecast),
    ).toBeGreaterThanOrEqual(1.45);
    expect(CONSULTING_LIGHT_COLORS.canvas).toBe("#FFFFFF");
    expect(CONSULTING_LIGHT_COLORS.primary).toBe("#00356B");

    for (const [, themeSpec, format, mode] of themeCases) {
      expect(Object.keys(themeSpec.colors)).toStrictEqual([...CONSULTING_COLOR_TOKENS]);
      expect(themeSpec.colors).toStrictEqual(
        mode === "light" ? CONSULTING_LIGHT_COLORS : CONSULTING_DARK_COLORS,
      );
      expect(themeSpec.fonts).toStrictEqual({
        sans: ["Instrument Sans"],
        serif: ["Newsreader"],
        mono: ["JetBrains Mono"],
      });
      expect(Object.keys(themeSpec.textStyles)).toStrictEqual([...CONSULTING_TEXT_STYLES]);
      expect(themeSpec.textStyles["kpiDelta"]).toStrictEqual(
        format === "16:9"
          ? { fontRole: "sans", size: 9, weight: 600, leading: 12, color: "muted", tnum: true }
          : { fontRole: "sans", size: 13, weight: 600, leading: 17, color: "muted", tnum: true },
      );
      expect(themeSpec.textStyles["disclaimer"]?.size).toBe(format === "16:9" ? 8 : 8.5);
      expect(themeSpec.textStyles["disclaimer"]?.leading).toBe(format === "16:9" ? 9.5 : 10.25);
      expect(themeSpec.textStyles["tableRegularSubtotal"]?.weight).toBe(600);
      expect(themeSpec.textStyles["tableScheduleSubtotal"]?.weight).toBe(600);
      expect(Object.keys(themeSpec.tableStyles)).toStrictEqual([...CONSULTING_TABLE_STYLES]);
      expect(themeSpec.tableStyles["regular"]?.subtotalTextStyle).toBe("tableRegularSubtotal");
      expect(themeSpec.tableStyles["schedule"]?.subtotalTextStyle).toBe("tableScheduleSubtotal");
      expect(themeSpec.tableStyles["regular"]?.headerRowRule).toStrictEqual({
        type: "solid",
        weight: 0.45,
        color: "borderLight",
      });
      expect(themeSpec.tableStyles["schedule"]?.headerRowRule).toStrictEqual({
        type: "solid",
        weight: 0.45,
        color: "borderLight",
      });
      expect(themeSpec.chart).toBeDefined();
      expect(themeSpec.chart?.positiveColor).toBe("positive");
      expect(themeSpec.chart?.negativeColor).toBe("negative");
      expect(themeSpec.chart?.mutedBarColor).toBe("series5");
      const chartKeys = Object.keys(themeSpec.chart ?? {});
      const forecastIdx = chartKeys.indexOf("forecastColor");
      expect(chartKeys.slice(forecastIdx, forecastIdx + 4)).toStrictEqual([
        "forecastColor",
        "positiveColor",
        "negativeColor",
        "mutedBarColor",
      ]);
      expect(themeSpec.chart?.compactThresholds).toStrictEqual(
        format === "16:9"
          ? { narrowWidth: 300, shortHeight: 190 }
          : { narrowWidth: 260, shortHeight: 180 },
      );
      expect(themeSpec.chart?.minPlotSize).toStrictEqual({ width: 80, height: 50 });
      expect(Object.hasOwn(themeSpec.chart?.typography.regular ?? {}, "titleSize")).toBe(false);
    }
  });

  it("keeps light and dark JSON themes structurally identical outside colors", () => {
    expect(JSON.stringify(stripThemeColors(CONSULTING_LIGHT_16X9))).toBe(
      JSON.stringify(stripThemeColors(CONSULTING_DARK_16X9)),
    );
    expect(JSON.stringify(stripThemeColors(CONSULTING_LIGHT_4X5))).toBe(
      JSON.stringify(stripThemeColors(CONSULTING_DARK_4X5)),
    );
  });

  it("compiles every canonical JSON theme cleanly through f10-core Pass 1-4 with bundled fonts", () => {
    for (const [, themeSpec, format] of themeCases) {
      const profile = resolveFormatProfile(format);
      const spec = document({
        defaultPageSize: { width: profile.pageWidth, height: profile.pageHeight },
        themes: { active: themeSpec },
        defaultTheme: "active",
        pages: [
          page(
            { fill: "canvas" },
            stack({ gap: 6 }, [
              text("slideTitle", "Consulting theme check"),
              text("body", "Instrument Sans body with tnum 123,456"),
              text("body", [span({ fontRole: "serif" }, "Newsreader serif 123,456")]),
              text("mono", "JetBrains Mono 0123456789"),
            ]),
          ),
        ],
      });
      const compiled = compile(spec);
      try {
        expect(compiled.diagnostics()).toStrictEqual([]);
        expect(compiled.summary().canEmitPdf).toBe(true);
        const pdf = compiled.emitPdf();
        expect(new TextDecoder().decode(pdf.subarray(0, 8))).toBe("%PDF-1.7");
      } finally {
        compiled.dispose();
      }
    }
  });

  it("returns frozen theme pairs from consultingThemes() and rejects invalid format", () => {
    const defaultPair = consultingThemes();
    expect(defaultPair.light).toBe(CONSULTING_LIGHT_16X9);
    expect(defaultPair.dark).toBe(CONSULTING_DARK_16X9);
    expect(Object.isFrozen(defaultPair)).toBe(true);

    const portraitPair = consultingThemes("4:5");
    expect(portraitPair.light).toBe(CONSULTING_LIGHT_4X5);
    expect(portraitPair.dark).toBe(CONSULTING_DARK_4X5);

    const nullProto: unknown = Object.create(null);
    expectF10Error(
      () => Reflect.apply(consultingThemes, undefined, ["A4"]),
      "INVALID_VALUE",
      "format",
    );
    expectF10Error(
      () => Reflect.apply(createConsulting, undefined, ["A4"]),
      "INVALID_VALUE",
      "format",
    );
    expectF10Error(
      () => Reflect.apply(createConsulting, undefined, [nullProto]),
      "INVALID_VALUE",
      "format",
    );
    expectF10Error(
      () => Reflect.apply(createConsulting, undefined, [null]),
      "INVALID_VALUE",
      "format",
    );
    expectF10Error(
      () => Reflect.apply(createConsulting, undefined, [16]),
      "INVALID_VALUE",
      "format",
    );
  });

  it("validates calibrated format profile geometry invariants", () => {
    expect(Object.isFrozen(CONSULTING_FORMATS)).toBe(true);

    const wide = resolveFormatProfile("16:9");
    expect(Object.hasOwn(wide, "kpiDeltaSize")).toBe(false);
    expect(wide.gaps.eyebrowToTitle).toBe(3);
    expect(wide.gaps.tocColumns).toBe(18);
    expect(wide.pageWidth).toBe(960);
    expect(wide.pageHeight).toBe(540);
    expect(wide.pageWidth - 2 * wide.padX).toBe(wide.bodyWidth);
    expect(wide.pageHeight - wide.topBand - wide.botBand).toBe(wide.containerHeight);
    expect(wide.containerHeight - wide.insets.titleTop).toBe(462);
    expect(wide.titleBand).toBe(85.5);
    expect(wide.dividedInsetX).toBe(16.5);
    expect(wide.dividedInsetY).toBe(15);
    expect(wide.tintedCardPadding).toBe(12);
    expect(wide.cardFooterMinGap).toBe(9);
    expect(wide.heroMetaLayout).toBe("row");
    expect(wide.listMarker.squareSize).toBe(2.75);
    expect(wide.listMarker.squareIndent).toBe(9);
    expect(wide.listMarker.dashIndent).toBe(11);
    expect(wide.listMarker.numberIndent).toBe(18);

    const portrait = resolveFormatProfile("4:5");
    expect(Object.hasOwn(portrait, "kpiDeltaSize")).toBe(false);
    expect(portrait.gaps.eyebrowToTitle).toBe(4);
    expect(portrait.gaps.tocColumns).toBe(18);
    expect(portrait.pageWidth).toBe(540);
    expect(portrait.pageHeight).toBe(675);
    expect(portrait.pageWidth - 2 * portrait.padX).toBe(portrait.bodyWidth);
    expect(portrait.pageHeight - portrait.topBand - portrait.botBand).toBe(
      portrait.containerHeight,
    );
    expect(portrait.containerHeight - portrait.insets.titleTop).toBe(576);
    expect(portrait.titleBand).toBe(150);
    expect(portrait.heroMetaLayout).toBe("stack");
    expect(portrait.listMarker.squareSize).toBe(4);
    expect(portrait.listMarker.squareIndent).toBe(14);
    expect(portrait.listMarker.dashIndent).toBe(16);
    expect(portrait.listMarker.numberIndent).toBe(28);
  });

  it("rejects malformed payloads in parseThemeJson with structured F10Error astPath", () => {
    const validBase = readRawJson(SRC_THEMES_DIR, "consulting-16x9-light.json");
    expect(parseThemeJson(validBase)).toStrictEqual(validBase);

    expectF10Error(() => parseThemeJson(null, "root"), "INVALID_VALUE", "root");
    expectF10Error(() => parseThemeJson([], "root"), "INVALID_VALUE", "root");
    expectF10Error(
      () => parseThemeJson({ ...CONSULTING_LIGHT_16X9, extra: 1 }, "root"),
      "INVALID_VALUE",
      "root.extra",
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            colors: { ...CONSULTING_LIGHT_16X9.colors, bad: "navy" },
          },
          "t",
        ),
      "INVALID_COLOR",
      't.colors["bad"]',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            colors: { "#bad": "#FFFFFF" },
          },
          "t",
        ),
      "INVALID_COLOR",
      't.colors["#bad"]',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            textStyles: {
              body: { fontRole: "sans", size: Number.NaN, weight: 400, leading: 14, color: "body" },
            },
          },
          "t",
        ),
      "INVALID_VALUE",
      't.textStyles["body"].size',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            textStyles: {
              body: {
                fontRole: "sans",
                size: 10,
                weight: 400,
                leading: 14,
                color: "body",
                bogus: true,
              },
            },
          },
          "t",
        ),
      "INVALID_VALUE",
      't.textStyles["body"].bogus',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            tableStyles: {
              bad: {
                cellPadding: { top: 4, right: 4, bottom: 4, left: 4 },
                textStyle: "body",
                valign: "stretch",
              },
            },
          },
          "t",
        ),
      "INVALID_VALUE",
      't.tableStyles["bad"].valign',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            tableStyles: {
              bad: {
                cellPadding: { top: 4, right: 4, bottom: 4, left: 4 },
                textStyle: "body",
                headerFill: { type: "radialGradient" },
              },
            },
          },
          "t",
        ),
      "INVALID_VALUE",
      't.tableStyles["bad"].headerFill.type',
    );
    expectF10Error(
      () =>
        parseThemeJson(
          {
            ...CONSULTING_LIGHT_16X9,
            tableStyles: {
              bad: {
                cellPadding: { top: 4, right: 4, bottom: 4, left: 4 },
                textStyle: "body",
                topRule: { type: "wavy", weight: 1, color: "primary" },
              },
            },
          },
          "t",
        ),
      "INVALID_VALUE",
      't.tableStyles["bad"].topRule.type',
    );
    for (const missingSlot of ["positiveColor", "negativeColor", "mutedBarColor"] as const) {
      const partialChart: Record<string, unknown> = { ...CONSULTING_LIGHT_16X9.chart };
      Reflect.deleteProperty(partialChart, missingSlot);
      expectF10Error(
        () =>
          parseThemeJson(
            {
              ...CONSULTING_LIGHT_16X9,
              chart: partialChart,
            },
            "t",
          ),
        "INVALID_VALUE",
        `t.chart.${missingSlot}`,
      );
    }
  });

  it("supports optional linearGradient fills, double borders, and omitted chart in parseThemeJson", () => {
    const custom = {
      colors: { bg: "#FFFFFF", ink: "#112233CC" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, italic: true, leading: 14, color: "ink" },
      },
      tableStyles: {
        fancy: {
          cellPadding: { top: 4, right: 6, bottom: 4, left: 6 },
          headerPadding: { top: 6, right: 6, bottom: 6, left: 6 },
          textStyle: "body",
          headerFill: {
            type: "linearGradient",
            start: { x: 0, y: 0 },
            end: { x: 1, y: 0 },
            stops: [
              { offset: 0, color: "bg" },
              { offset: 1, color: "ink" },
            ],
          },
          bottomRule: { type: "double", weight: 0.75, gap: 1.5, color: "ink" },
          rowRule: { type: "dashed", weight: 0.5, color: "ink" },
          colRule: { type: "dotted", weight: 0.5, color: "ink" },
        },
      },
    };
    expect(parseThemeJson(custom)).toStrictEqual(custom);
  });
});
