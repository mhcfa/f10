import { describe, expect, it } from "vitest";

import { F10Error, isF10Error } from "../../src/errors.js";
import {
  clamp01,
  easeInOutCubic,
  easeOutCubic,
  lateFade,
  lerp,
  normalizeZero,
} from "../../src/video/easing.js";
import {
  beatKey,
  countSpeechUnits,
  estimateSpeechDurationSec,
  expandPronunciations,
  resolveBeatSpeech,
  resolveStoryboardSpeech,
} from "../../src/video/pronunciation.js";
import type { StoryboardSpec } from "../../src/video/spec.js";

describe("video easing math", () => {
  it("normalizes -0 and clamps out-of-range / NaN inputs cleanly", () => {
    expect(Object.is(normalizeZero(-0), 0)).toBe(true);
    expect(normalizeZero(-3.5)).toBe(-3.5);
    expect(Object.is(clamp01(-0), 0)).toBe(true);
    expect(clamp01(-10)).toBe(0);
    expect(clamp01(Number.NEGATIVE_INFINITY)).toBe(0);
    expect(clamp01(Number.NaN)).toBe(0);
    expect(clamp01(10)).toBe(1);
    expect(clamp01(Number.POSITIVE_INFINITY)).toBe(1);
    expect(lerp(10, 20, 0)).toBe(10);
    expect(lerp(10, 20, 1)).toBe(20);
    expect(lerp(10, 20, 0.5)).toBe(15);
    expect(Object.is(lerp(-0, 5, 0), 0)).toBe(true);
  });

  it("satisfies exact endpoints, monotonicity, and symmetry for easeOutCubic and easeInOutCubic", () => {
    for (const fn of [easeOutCubic, easeInOutCubic]) {
      expect(Object.is(fn(0), 0)).toBe(true);
      expect(Object.is(fn(-0), 0)).toBe(true);
      expect(fn(1)).toBe(1);
      let prev = 0;
      for (let i = 0; i <= 100; i += 1) {
        const u = i / 100;
        const v = fn(u);
        expect(Number.isFinite(v)).toBe(true);
        expect(Object.is(v, -0)).toBe(false);
        expect(v).toBeGreaterThanOrEqual(prev - 1e-12);
        expect(v).toBeLessThanOrEqual(1);
        prev = v;
      }
    }

    // Exact complementarity of easeInOutCubic for zero-flash spotlight cross-fading.
    for (let i = 0; i <= 100; i += 1) {
      const u = i / 100;
      const sum = easeInOutCubic(u) + easeInOutCubic(1 - u);
      expect(Math.abs(sum - 1)).toBeLessThanOrEqual(1e-12);
    }
    expect(easeInOutCubic(0.5)).toBe(0.5);
  });

  it("evaluates lateFade cleanly across boundaries and custom windows", () => {
    expect(lateFade(0)).toBe(0);
    expect(lateFade(0.85)).toBe(0);
    expect(lateFade(0.925)).toBeCloseTo(0.5, 12);
    expect(lateFade(1)).toBe(1);

    expect(lateFade(0.6, 0.6, 1.0)).toBe(0);
    expect(lateFade(0.8, 0.6, 1.0)).toBeCloseTo(0.5, 12);
    expect(lateFade(1.0, 0.6, 1.0)).toBe(1);
    expect(lateFade(0.5, 0.8, 0.6)).toBe(0);
    expect(lateFade(0.8, 0.8, 0.6)).toBe(1);
  });
});

describe("pronunciation expansion and speech resolution (Scenario 2)", () => {
  it("expands overlapping keys longest-first in a single pass with ASCII-only word boundaries and $-safe replacement", () => {
    const dict: Readonly<Record<string, string>> = {
      FY26: "fiscal twenty six",
      FY26E: "fiscal twenty six estimate",
      YoY: "year over year",
      bps: "basis points",
      AI: "artificial intelligence",
      "+180 bps": "plus 180 basis points",
      "$1.2B": "$& $1 one point two billion dollars",
      净利润: "jing li run",
      A: "B",
      B: "C",
    };

    const input =
      "FY26E vs FY26: CLAIM AI-first revenue $1.2B, margin +180 bps YoY (50 bps core), 公司净利润增长, A B.";
    const output = expandPronunciations(input, dict);

    expect(output).toBe(
      "fiscal twenty six estimate vs fiscal twenty six: CLAIM artificial intelligence-first revenue $& $1 one point two billion dollars, margin plus 180 basis points year over year (50 basis points core), 公司jing li run增长, B C.",
    );
  });

  it("rejects empty pronunciation keys and ignores prototype-chain keys", () => {
    let caught: unknown;
    try {
      expandPronunciations("hello", { "": "bad" });
    } catch (err: unknown) {
      caught = err;
    }
    expect(caught).toBeInstanceOf(F10Error);
    if (isF10Error(caught)) {
      expect(caught.code).toBe("INVALID_VALUE");
      expect(caught.astPath).toBe('pronunciations[""]');
    }

    const withProtoKeys: Record<string, string> = {
      constructor: "builder",
      toString: "stringified",
    };
    expect(expandPronunciations("hasOwnProperty constructor toString", withProtoKeys)).toBe(
      "hasOwnProperty builder stringified",
    );
  });

  it("applies say verbatim escape hatch while preserving intentional newlines in captionText", () => {
    const dict = { FY26E: "fiscal twenty six estimate", YoY: "year over year" };

    const captionOnly = resolveBeatSpeech(
      {
        caption: "  FY26E   revenue  \n  up   18%   YoY  ",
      },
      dict,
    );
    expect(captionOnly.captionText).toBe("FY26E revenue\nup 18% YoY");
    expect(captionOnly.spokenText).toBe("fiscal twenty six estimate revenue up 18% year over year");

    const withSay = resolveBeatSpeech(
      {
        caption: "FY26E revenue\nup 18% YoY",
        say: "  FY26E   stays   verbatim\tand   clean  ",
      },
      dict,
    );
    expect(withSay.captionText).toBe("FY26E revenue\nup 18% YoY");
    expect(withSay.spokenText).toBe("FY26E stays verbatim and clean");

    const silent = resolveBeatSpeech({ pauseAfter: 1.0 }, dict);
    expect(silent).toEqual({});
  });

  it("resolves storyboard speech with deterministic beatKey fallbacks and estimates duration deterministically", () => {
    const sb: StoryboardSpec = {
      pronunciations: { EBITDA: "ee bit dah" },
      scenes: [
        {
          pageId: "p1",
          beats: [
            { id: "intro", caption: "EBITDA expanded\nstrongly." },
            { caption: "Second beat", say: "Custom EBITDA reading." },
            { pauseAfter: 0.5 },
          ],
        },
      ],
    };

    const resolved = resolveStoryboardSpeech(sb);
    expect(resolved).toEqual([
      {
        sceneIndex: 0,
        beatIndex: 0,
        beatKey: "intro",
        beatId: "intro",
        captionText: "EBITDA expanded\nstrongly.",
        spokenText: "ee bit dah expanded strongly.",
      },
      {
        sceneIndex: 0,
        beatIndex: 1,
        beatKey: "scene-0.beat-1",
        captionText: "Second beat",
        spokenText: "Custom EBITDA reading.",
      },
      {
        sceneIndex: 0,
        beatIndex: 2,
        beatKey: "scene-0.beat-2",
      },
    ]);

    expect(beatKey(0, 1, undefined)).toBe("scene-0.beat-1");
    expect(beatKey(0, 1, "custom")).toBe("custom");

    expect(countSpeechUnits("Hello world FY26")).toEqual({ wordCount: 3, cjkCount: 0 });
    expect(countSpeechUnits("Q3 营收同比增长18%")).toEqual({ wordCount: 2, cjkCount: 6 });

    expect(estimateSpeechDurationSec("one two three four five", 1.0)).toBeCloseTo(2.0, 12);
    expect(estimateSpeechDurationSec("one two three four five", 2.0)).toBeCloseTo(1.0, 12);
    expect(estimateSpeechDurationSec("一二三四五六七八九十", 1.0)).toBeCloseTo(2.4, 12);
    expect(estimateSpeechDurationSec("   ")).toBe(0);
  });

  it("expands multi-word pronunciations across caption line breaks while preserving visual caption newlines", () => {
    const res = resolveBeatSpeech(
      { caption: "Margin +180\nbps YoY." },
      { "+180 bps": "plus 180 basis points", YoY: "year over year" },
    );
    expect(res.captionText).toBe("Margin +180\nbps YoY.");
    expect(res.spokenText).toBe("Margin plus 180 basis points year over year.");
  });
});
