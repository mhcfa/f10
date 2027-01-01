import { spawnSync } from "node:child_process";

import { describe, expect, it } from "vitest";

import type { DocumentTargets } from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import {
  auditResolvedVideoTimeline,
  auditVideoTimeline,
  validateAuditThresholds,
} from "../../src/video/audit.js";
import {
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  VIDEO_PRESETS,
  formatSrt,
  formatVideoAuditText,
  formatVtt,
  isVideoAuditDiagnosticCode,
  scene,
  storyboard,
  target,
} from "../../src/video/index.js";
import type { CaptionCue, VideoAuditReport } from "../../src/video/index.js";
import { resolveStoryboard } from "../../src/video/resolver/index.js";
import { extractCaptionCues, validateSidecarOptions } from "../../src/video/sidecar.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";

const RECT = { x: 0, y: 0, width: 200, height: 100 };

function makeAuditTargets(): DocumentTargets {
  return {
    pages: [
      {
        page: 1,
        pageId: "p1",
        size: { width: 960, height: 540 },
        nodes: [
          { id: "hero", kind: "box", astPath: "hero", rect: RECT },
          { id: "photo", kind: "image", astPath: "photo", rect: RECT },
          { id: "unused-on-p1", kind: "text", astPath: "unused", rect: RECT },
          {
            id: "bars",
            kind: "chart",
            astPath: "bars",
            rect: RECT,
            detail: {
              type: "chart",
              preset: "timelineBars",
              categories: ["Q1", "Q2"],
              series: [],
              marks: [],
              targets: [
                {
                  target: { kind: "bar", categoryIndex: 0 },
                  label: "Q1",
                  hasShape: true,
                  hasLabel: true,
                },
                {
                  target: { kind: "bar", categoryIndex: 1 },
                  label: "Q2",
                  hasShape: true,
                  hasLabel: true,
                },
              ],
            },
          },
        ],
        spans: [],
      },
      {
        page: 2,
        pageId: "p2",
        size: { width: 960, height: 540 },
        nodes: [{ id: "p2-title", kind: "text", astPath: "p2-title", rect: RECT }],
        spans: [],
      },
      {
        page: 3,
        pageId: "unreferenced-page",
        size: { width: 960, height: 540 },
        nodes: [{ id: "should-not-warn", kind: "box", astPath: "p3-box", rect: RECT }],
        spans: [],
      },
    ],
  };
}

describe(".srt and .vtt sidecar formatting (Scenario 8)", () => {
  const targets = makeAuditTargets();

  it("produces valid monotonic SubRip and WebVTT with Latin/CJK wrapping, escaping, and silent/uncaptioned beat omission", () => {
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.4 },
          beats: [
            {
              id: "b1",
              caption: "Revenue grew 18% --> Q4 momentum\nwith A & B <stronger> margins",
              durationSec: 1.5,
              pauseAfter: 0.5,
            },
            {
              id: "b2-silent",
              pauseAfter: 0.5,
            },
            {
              id: "b3-cjk",
              caption: "今年第三季度公司核心业务营收同比增长超过百分之十八，利润率持续改善。",
              durationSec: 1.5,
              pauseAfter: 0.5,
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [
            {
              id: "b4-uncaptioned-audio",
              audioFile: "audio/b4.wav",
              pauseAfter: 0.5,
            },
          ],
        }),
      ],
    });

    const timeline = solveVideoTimeline({
      storyboard: sb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
      beatDurations: { "b4-uncaptioned-audio": 1.0 },
    });

    const cues = extractCaptionCues(timeline);
    expect(cues).toHaveLength(2);
    expect(cues[0]?.index).toBe(1);
    expect(cues[0]?.id).toBe("b1");
    expect(cues[1]?.index).toBe(2);
    expect(cues[1]?.id).toBe("b3-cjk");

    const srt = formatSrt(cues, { maxCharsPerLine: 26 });
    expect(srt).toContain("1\n00:00:00,000 --> 00:00:02,000\n");
    expect(srt).toContain("2\n00:00:02,500 --> 00:00:04,100\n");
    // CJK line wrapping avoids starting a wrapped line with closing punctuation
    const srtLines = srt.split("\n");
    for (const line of srtLines) {
      expect(line.startsWith("，")).toBe(false);
      expect(line.startsWith("。")).toBe(false);
    }

    const vtt = formatVtt(cues, { maxCharsPerLine: 26 });
    expect(vtt.startsWith("WEBVTT\n\n")).toBe(true);
    expect(vtt).toContain("00:00:00.000 --> 00:00:02.000");
    expect(vtt).toContain("--&gt;");
    expect(vtt).toContain("&amp;");
    expect(vtt).toContain("&lt;stronger&gt;");

    // Non-array inputs (including SolvedVideoTimeline) are rejected strictly with F10Error("INVALID_VALUE")
    for (const badInput of [timeline, null, undefined, {}, "not-cues"]) {
      for (const formatter of [formatSrt, formatVtt]) {
        let caught: unknown;
        try {
          Reflect.apply(formatter, undefined, [badInput]);
        } catch (err: unknown) {
          caught = err;
        }
        expect(caught).toBeInstanceOf(F10Error);
        if (isF10Error(caught)) {
          expect(caught.code).toBe("INVALID_VALUE");
        }
      }
    }
  });

  it("handles empty cue lists, integer-ms rounding (1.9996s -> 00:00:02,000), blank internal lines, and invalid options", () => {
    expect(formatSrt([])).toBe("");
    expect(formatVtt([])).toBe("WEBVTT\n");

    const roundingCues: readonly CaptionCue[] = [
      {
        index: 1,
        sceneIndex: 0,
        beatIndex: 0,
        startSec: 0,
        endSec: 1.9996,
        text: "Line 1\n\n   \nLine 2",
      },
      {
        index: 2,
        sceneIndex: 0,
        beatIndex: 1,
        startSec: 1.9,
        endSec: 1.9,
        text: "Clamped non-overlap",
      },
    ];

    const srt = formatSrt(roundingCues);
    expect(srt).toContain("00:00:00,000 --> 00:00:02,000\nLine 1\nLine 2");
    expect(srt).toContain("00:00:02,000 --> 00:00:02,001\nClamped non-overlap");

    let caught: unknown;
    try {
      formatSrt(roundingCues, { maxCharsPerLine: 5 });
    } catch (err: unknown) {
      caught = err;
    }
    expect(caught).toBeInstanceOf(F10Error);
    if (isF10Error(caught)) {
      expect(caught.code).toBe("INVALID_VALUE");
    }
  });

  it("splits CRLF and bare CR line breaks cleanly and rejects non-finite cue timestamps in formatSrt and formatVtt", () => {
    const crCues: readonly CaptionCue[] = [
      {
        index: 1,
        sceneIndex: 0,
        beatIndex: 0,
        startSec: 0,
        endSec: 2,
        text: "First\r\nSecond\rThird",
      },
    ];
    const srt = formatSrt(crCues);
    expect(srt).toBe("1\n00:00:00,000 --> 00:00:02,000\nFirst\nSecond\nThird\n");
    expect(srt.includes("\r")).toBe(false);

    const vtt = formatVtt(crCues);
    expect(vtt).toBe("WEBVTT\n\n00:00:00.000 --> 00:00:02.000\nFirst\nSecond\nThird\n");
    expect(vtt.includes("\r")).toBe(false);

    const badTimestamps: readonly [number, number][] = [
      [Number.NaN, 1],
      [0, Number.NaN],
      [Number.POSITIVE_INFINITY, 1],
      [0, Number.NEGATIVE_INFINITY],
    ];
    for (const [startSec, endSec] of badTimestamps) {
      const badCue: readonly CaptionCue[] = [
        { index: 1, sceneIndex: 0, beatIndex: 0, startSec, endSec, text: "Bad time" },
      ];
      for (const formatter of [formatSrt, formatVtt]) {
        let errCaught: unknown;
        try {
          formatter(badCue);
        } catch (err: unknown) {
          errCaught = err;
        }
        expect(errCaught).toBeInstanceOf(F10Error);
        if (isF10Error(errCaught)) {
          expect(errCaught.code).toBe("INVALID_VALUE");
        }
      }
    }
  });

  it("omits WebVTT reserved-prefix, NUL, and whitespace-only cue IDs while preserving valid IDs and FFmpeg parseability, and validates options via validateSidecarOptions", () => {
    const omittedIds = [
      "NOTE",
      "NOTE comment",
      "NOTE\tcomment",
      "  NOTE  ",
      "NOTES",
      "NOTE-1",
      "STYLE",
      "STYLE ",
      "STYLE foo",
      "STYLE-1",
      "REGION",
      "REGION ",
      "REGION id=1",
      "REGION-1",
      "WEBVTT",
      "WEBVTT foo",
      "WEBVTT-1",
      "foo\0bar",
      "   ",
      "\t",
    ];
    const preservedIds = ["normal", "cue-1", "note", "notes", "style", "aNOTE"];
    const allIds = [...omittedIds, ...preservedIds];

    const cues: CaptionCue[] = allIds.map((id, i) => ({
      index: i + 1,
      id,
      sceneIndex: 0,
      beatIndex: i,
      startSec: i,
      endSec: i + 0.8,
      text: `Cue payload ${i + 1}`,
    }));

    const vtt = formatVtt(cues);
    expect(vtt.startsWith("WEBVTT\n\n")).toBe(true);
    expect(vtt.includes("\0")).toBe(false);

    const blocks = vtt.trim().split("\n\n").slice(1);
    expect(blocks).toHaveLength(allIds.length);

    for (let i = 0; i < omittedIds.length; i += 1) {
      const lines = blocks[i]?.split("\n") ?? [];
      expect(lines, `reserved/invalid id ${JSON.stringify(omittedIds[i])} must be omitted`).toEqual(
        [expect.stringContaining(" --> "), `Cue payload ${i + 1}`],
      );
    }
    for (let j = 0; j < preservedIds.length; j += 1) {
      const idx = omittedIds.length + j;
      const lines = blocks[idx]?.split("\n") ?? [];
      expect(lines, `valid id ${JSON.stringify(preservedIds[j])} must be preserved`).toEqual([
        preservedIds[j],
        expect.stringContaining(" --> "),
        `Cue payload ${idx + 1}`,
      ]);
    }

    // Falsifiable FFmpeg WebVTT demuxer check:
    // 1. Raw unescaped NOTE-1 cue WOULD be dropped by FFmpeg's webvttdec demuxer.
    const rawBadVtt =
      "WEBVTT\n\nNOTE-1\n00:00:00.000 --> 00:00:01.000\nDropped payload\n\ncue-ok\n00:00:01.000 --> 00:00:02.000\nKept payload\n";
    const badRes = spawnSync(
      "ffmpeg",
      ["-v", "error", "-f", "webvtt", "-i", "pipe:0", "-f", "srt", "pipe:1"],
      { input: rawBadVtt, encoding: "utf8" },
    );
    expect(badRes.status).toBe(0);
    expect(badRes.stdout).not.toContain("Dropped payload");
    expect(badRes.stdout).toContain("Kept payload");

    // 2. Formatted VTT retains every single cue (all 26 payloads) without any dropped cue.
    const goodRes = spawnSync(
      "ffmpeg",
      ["-v", "error", "-f", "webvtt", "-i", "pipe:0", "-f", "srt", "pipe:1"],
      { input: vtt, encoding: "utf8" },
    );
    expect(goodRes.status).toBe(0);
    expect(goodRes.stderr).toBe("");
    for (let i = 0; i < allIds.length; i += 1) {
      expect(goodRes.stdout).toContain(`Cue payload ${i + 1}`);
    }

    // Direct @internal validateSidecarOptions contract checks
    expect(validateSidecarOptions(undefined)).toBe(42);
    expect(validateSidecarOptions({})).toBe(42);
    expect(validateSidecarOptions({ maxCharsPerLine: 10 })).toBe(10);
    expect(validateSidecarOptions({ maxCharsPerLine: 28 })).toBe(28);
    for (const badOpt of [
      null,
      "42",
      [],
      { unknown: 1 },
      { maxCharsPerLine: 9 },
      { maxCharsPerLine: 20.5 },
      { maxCharsPerLine: Number.NaN },
    ]) {
      let caught: unknown;
      try {
        validateSidecarOptions(badOpt);
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }
  });
});

describe("temporal audit & text formatter (Scenario 1 & 6)", () => {
  const targets = makeAuditTargets();

  it("enumerates all 20 VIDEO_AUDIT_DIAGNOSTIC_CODES and rejects removed caption-slot codes", () => {
    expect(VIDEO_AUDIT_DIAGNOSTIC_CODES).toHaveLength(20);
    expect(isVideoAuditDiagnosticCode("MORPH_NO_MATCHED_TARGETS")).toBe(true);
    expect(isVideoAuditDiagnosticCode("MORPH_TARGET_HIDDEN_ON_ENTRY")).toBe(true);
    for (const code of VIDEO_AUDIT_DIAGNOSTIC_CODES) {
      expect(isVideoAuditDiagnosticCode(code)).toBe(true);
    }
    for (const removed of [
      "CAPTION_MISSING_GLYPH",
      "CAPTION_OVERFLOW",
      "CAPTION_LINE_LIMIT_EXCEEDED",
      "TRANSITION_CAPTION_MODE_MISMATCH",
      "NOT_A_CODE",
      123,
    ]) {
      expect(isVideoAuditDiagnosticCode(removed)).toBe(false);
    }
  });

  it("distinguishes advisory warnings (hasErrors: false) from hard errors and formats text cleanly without captions= metadata", () => {
    // 1. Advisory-warnings-only storyboard -> hasErrors MUST be false!
    const warnSb = storyboard({
      targetDurationSec: 5.0,
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.35 },
          beats: [
            {
              id: "fast-beat",
              caption:
                "One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen",
              durationSec: 1.0, // 16 words in 1s = 960 WPM -> HIGH_SPEECH_PACE
              pauseAfter: 0.5,
              actions: [
                // highlight before entrance in beat 1 -> ATTENTION_BEFORE_ENTRANCE
                { effect: "highlight", target: target.bar("bars", 0) },
                // reveal exceeds beat limit -> ACTION_EXCEEDS_BEAT
                { effect: "reveal", target: target.node("hero"), durationSec: 2.0 },
                { effect: "reveal", target: target.node("photo"), durationSec: 0.4 },
              ],
            },
            {
              id: "hold-beat",
              caption: "Long hold beat",
              durationSec: 1.0,
              pauseAfter: 9.0, // > 8s static hold -> LONG_STATIC_HOLD + DURATION_BUDGET_EXCEEDED
              actions: [{ effect: "revealChart", target: target.node("bars"), durationSec: 0.3 }],
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [
            {
              id: "end-beat",
              pauseAfter: 0.5,
              actions: [{ effect: "reveal", target: target.node("p2-title") }],
            },
          ],
        }),
      ],
    });

    // Default policy (Track 2 Scenario 6): unreferencedTargets stays populated while
    // UNREFERENCED_TARGET warning is opt-in via thresholds.warnUnreferencedTargets: true.
    const defaultReport = auditVideoTimeline({
      storyboard: warnSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });

    expect(defaultReport.hasErrors).toBe(false);
    expect(defaultReport.errorCount).toBe(0);
    const defaultWarnCodes = new Set(defaultReport.diagnostics.map((d) => d.code));
    expect(defaultWarnCodes).toEqual(
      new Set([
        "HIGH_SPEECH_PACE",
        "LONG_STATIC_HOLD",
        "DURATION_BUDGET_EXCEEDED",
        "ACTION_EXCEEDS_BEAT",
        "ATTENTION_BEFORE_ENTRANCE",
      ]),
    );
    expect(defaultReport.unreferencedTargets).toEqual([{ pageId: "p1", nodeId: "unused-on-p1" }]);

    // Opt-in thresholds.warnUnreferencedTargets: true emits UNREFERENCED_TARGET warnings.
    const warnReport = auditVideoTimeline({
      storyboard: warnSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
      thresholds: { warnUnreferencedTargets: true },
    });

    expect(warnReport.hasErrors).toBe(false);
    expect(warnReport.errorCount).toBe(0);
    const warnCodes = new Set(warnReport.diagnostics.map((d) => d.code));
    expect(warnCodes).toEqual(
      new Set([
        "UNREFERENCED_TARGET",
        "HIGH_SPEECH_PACE",
        "LONG_STATIC_HOLD",
        "DURATION_BUDGET_EXCEEDED",
        "ACTION_EXCEEDS_BEAT",
        "ATTENTION_BEFORE_ENTRANCE",
      ]),
    );
    expect(warnReport.unreferencedTargets).toEqual([{ pageId: "p1", nodeId: "unused-on-p1" }]);

    // Non-boolean thresholds.warnUnreferencedTargets throws F10Error("INVALID_VALUE").
    for (const badFlag of ["true", 1, null]) {
      let caught: unknown;
      try {
        Reflect.apply(auditVideoTimeline, undefined, [
          {
            storyboard: warnSb,
            targets,
            video: { widthPx: 1280, heightPx: 720, fps: 10 },
            thresholds: { warnUnreferencedTargets: badFlag },
          },
        ]);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }

    // Verify text formatting (no `captions=...` in header or scene lines)
    const text = formatVideoAuditText(warnReport);
    expect(text).toContain("Video Audit [OK] 1280x720 @ 10fps | errors=0 warnings=");
    expect(text).not.toContain("captions=");
    expect(text).toContain('Scene 0 (page 1 pageId="p1", transition=fade(0.35s))');
    expect(text).toContain("Timeline:");
    expect(text).toContain('beat "fast-beat"');
    expect(text).toContain("WARN [HIGH_SPEECH_PACE]");
    expect(text).toContain("WARN [LONG_STATIC_HOLD]");

    // 2. Hard errors: odd canvas width, finalPause < transitionDuration -> hasErrors: true!
    const errSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.5 },
          beats: [{ id: "b-err", caption: "Hi", durationSec: 1.0, pauseAfter: 0.2 }],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "b-ok", pauseAfter: 0.5 }],
        }),
      ],
    });

    const errReport = auditVideoTimeline({
      storyboard: errSb,
      targets,
      video: { widthPx: 1921, heightPx: 1080, fps: 30 },
    });
    expect(errReport.hasErrors).toBe(true);
    expect(errReport.errorCount).toBe(2);
    const errCodes = new Set(
      errReport.diagnostics.filter((d) => d.severity === "error").map((d) => d.code),
    );
    expect(errCodes).toEqual(new Set(["INVALID_VIDEO_CONFIG", "INVALID_TRANSITION_DURATION"]));
    expect(formatVideoAuditText(errReport)).toContain("Video Audit [FAIL]");
    expect(formatVideoAuditText(errReport)).toContain("ERROR [INVALID_VIDEO_CONFIG]");
    expect(formatVideoAuditText(errReport)).toContain("ERROR [INVALID_TRANSITION_DURATION]");
  });

  it("handles sparse solvedScene.beats indexing and partial-failure transitionStartFrame without misattribution or bogus warnings", () => {
    // Scenario A: Beat 0 fails with MISSING_BEAT_DURATION; Beat 1 draws an emphasisBox on "hero"
    // before its Beat 2 reveal entrance, and Beat 2 has an ACTION_EXCEEDS_BEAT reveal on "hero".
    // Sparse lookup by beatIndex MUST report ATTENTION_BEFORE_ENTRANCE on Beat 1 and
    // ACTION_EXCEEDS_BEAT on Beat 2 (not shift indices and drop Beat 2).
    const sparseSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "b0-missing",
              caption: "Spoken beat without duration",
            },
            {
              id: "b1-emphasis-early",
              durationSec: 1.0,
              pauseAfter: 0.0,
              actions: [{ effect: "emphasisBox", target: target.node("hero") }],
            },
            {
              id: "b2-exceed",
              durationSec: 0.5,
              pauseAfter: 0.0,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 1.2 }],
            },
          ],
        }),
      ],
    });
    const sparseReport = auditVideoTimeline({
      storyboard: sparseSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
    });
    expect(sparseReport.hasErrors).toBe(true);
    expect(
      sparseReport.diagnostics.some((d) => d.code === "MISSING_BEAT_DURATION" && d.beatIndex === 0),
    ).toBe(true);
    expect(
      sparseReport.diagnostics.some(
        (d) => d.code === "ATTENTION_BEFORE_ENTRANCE" && d.beatIndex === 1 && d.target === "hero",
      ),
    ).toBe(true);
    expect(
      sparseReport.diagnostics.some(
        (d) => d.code === "ACTION_EXCEEDS_BEAT" && d.beatIndex === 2 && d.target === "hero",
      ),
    ).toBe(true);

    // Scenario B: Beat 0 is short (0.2s) with a 0.15s reveal, Beat 1 fails with MISSING_BEAT_DURATION,
    // and scene has fade(0.5). Because final beat (Beat 1) is absent from solvedBeats, effective
    // transitionFrames MUST be 0 (transitionStartFrame === endFrame >= 0), producing ZERO bogus
    // ACTION_EXCEEDS_BEAT warning on Beat 0!
    const partialTransitionSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.5 },
          beats: [
            {
              id: "b0-short",
              durationSec: 0.2,
              pauseAfter: 0.0,
              actions: [{ effect: "reveal", target: target.node("hero"), durationSec: 0.15 }],
            },
            {
              id: "b1-missing-final",
              caption: "Missing final beat duration",
            },
          ],
        }),
        scene({
          pageId: "p2",
          beats: [{ id: "s1-ok", pauseAfter: 0.5 }],
        }),
      ],
    });
    const partialReport = auditVideoTimeline({
      storyboard: partialTransitionSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
    });
    expect(partialReport.hasErrors).toBe(true);
    expect(
      partialReport.diagnostics.some(
        (d) => d.code === "MISSING_BEAT_DURATION" && d.sceneIndex === 0 && d.beatIndex === 1,
      ),
    ).toBe(true);
    expect(partialReport.diagnostics.some((d) => d.code === "ACTION_EXCEEDS_BEAT")).toBe(false);
  });

  it("carries minute rollover cleanly in formatVideoAuditText clock formatting (59.996 -> 01:00.00)", () => {
    const report: VideoAuditReport = {
      hasErrors: false,
      errorCount: 0,
      warningCount: 0,
      video: { widthPx: 1920, heightPx: 1080, fps: 30 },
      totalDurationSec: 59.996,
      totalFrames: 1800,
      uniqueRenderUnits: 2,
      activeFrames: 0,
      staticHoldFrames: 1800,
      transitionFrames: 0,
      scenes: [
        {
          sceneIndex: 0,
          page: 1,
          pageId: "p1",
          startSec: 0,
          endSec: 59.996,
          transition: { type: "cut" },
          beats: [
            {
              sceneIndex: 0,
              beatIndex: 0,
              beatKey: "b0",
              startSec: 59.994,
              endSec: 59.996,
              activeDurationSec: 0,
              pauseAfterSec: 0.002,
              exactSilencePadSec: 0.002,
              actions: [],
            },
          ],
        },
      ],
      unreferencedTargets: [],
      diagnostics: [],
    };
    const text = formatVideoAuditText(report);
    expect(text).toContain("[00:00.00 - 01:00.00]");
    expect(text).toContain("[00:59.99 - 01:00.00]");
    expect(text).not.toContain("00:60.00");
  });

  it("formats zoom actions and camera timing warnings cleanly in auditVideoTimeline / formatVideoAuditText", () => {
    const zoomTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            {
              id: "focus-card",
              kind: "box",
              astPath: "pages[0].root",
              rect: { x: 80, y: 80, width: 320, height: 180 },
            },
          ],
          spans: [],
        },
      ],
    };
    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "z0",
                caption: "Zooming into the focus card.",
                durationSec: 1.0,
                pauseAfter: 0.2,
                actions: [
                  { effect: "zoom", target: target.node("focus-card"), durationSec: 0.6 },
                  { effect: "highlight", target: target.node("focus-card") },
                ],
              },
              {
                id: "z1",
                caption: "Explicit rect zoom.",
                durationSec: 0.4,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    rect: { x: 100, y: 100, width: 300, height: 180 },
                    durationSec: 0.8,
                  },
                  {
                    effect: "highlight",
                    rect: { x: 100, y: 100, width: 300, height: 180 },
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: zoomTargets,
      video: { widthPx: 960, heightPx: 540, fps: 10 },
    });
    expect(report.hasErrors).toBe(false);
    expect(report.scenes[0]?.beats[0]?.actions).toEqual([
      "zoom(focus-card)",
      "highlight(focus-card)",
    ]);
    expect(report.scenes[0]?.beats[1]?.actions).toEqual([
      "zoom(rect:100,100,300x180)",
      "highlight(rect:100,100,300x180)",
    ]);
    expect(report.diagnostics.some((d) => d.code === "ACTION_EXCEEDS_BEAT")).toBe(true);
    const formatted = formatVideoAuditText(report);
    expect(formatted).toContain("zoom(focus-card)");
    expect(formatted).toContain("highlight(focus-card)");
    expect(formatted).toContain("zoom(rect:100,100,300x180)");
    expect(formatted).toContain("highlight(rect:100,100,300x180)");
    expect(formatted).toContain("ACTION_EXCEEDS_BEAT");
  });

  it("formats multi-target entrances, sankeyPath actions, and sankeyPath timing warnings in auditVideoTimeline", () => {
    const sankeyAuditTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "kpi-1", kind: "box", astPath: "kpi-1", rect: RECT },
            { id: "kpi-2", kind: "box", astPath: "kpi-2", rect: RECT },
            {
              id: "sk",
              kind: "chart",
              astPath: "sk",
              rect: RECT,
              detail: {
                type: "chart",
                preset: "sankey",
                categories: [],
                series: [],
                marks: [],
                sankeyStages: [
                  { stageIndex: 0, label: "S0", nodeIds: ["rev"] },
                  { stageIndex: 1, label: "S1", nodeIds: ["gp"] },
                  { stageIndex: 2, label: "S2", nodeIds: ["fcf"] },
                ],
                targets: [
                  {
                    target: { kind: "sankeyNode", nodeId: "rev" },
                    label: "Rev",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "gp" },
                    label: "GP",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyNode", nodeId: "fcf" },
                    label: "FCF",
                    hasShape: true,
                    hasLabel: true,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "rev", targetId: "gp" },
                    hasShape: true,
                    hasLabel: false,
                  },
                  {
                    target: { kind: "sankeyLink", sourceId: "gp", targetId: "fcf" },
                    hasShape: true,
                    hasLabel: false,
                  },
                ],
              },
            },
          ],
          spans: [],
        },
      ],
    };

    // 5 hops at 0.3s = 1.5s > beat 0 duration 1.0s -> ACTION_EXCEEDS_BEAT;
    // highlight at t=0.1s precedes final hop `fcf` at t=1.2s -> ATTENTION_BEFORE_ENTRANCE.
    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "b0",
                durationSec: 1.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "reveal",
                    targets: [target.node("kpi-1"), target.node("kpi-2")],
                    staggerSec: 0.1,
                    durationSec: 0.3,
                  },
                  {
                    effect: "revealChart",
                    target: target.sankeyPath("sk", ["rev", "gp", "fcf"]),
                    durationSec: 0.3,
                  },
                  {
                    effect: "highlight",
                    target: target.sankeyPath("sk", ["rev", "gp", "fcf"]),
                    delaySec: 0.1,
                  },
                ],
              },
            ],
          }),
        ],
      }),
      targets: sankeyAuditTargets,
      video: { widthPx: 960, heightPx: 540, fps: 10 },
    });
    expect(report.hasErrors).toBe(false);
    expect(report.diagnostics.some((d) => d.code === "ACTION_EXCEEDS_BEAT")).toBe(true);
    expect(report.diagnostics.some((d) => d.code === "ATTENTION_BEFORE_ENTRANCE")).toBe(true);
    const formatted = formatVideoAuditText(report);
    expect(formatted).toContain("reveal([kpi-1, kpi-2])");
    expect(formatted).toContain('revealChart(sk.sankeyPath("rev"->"gp"->"fcf"))');
    expect(formatted).toContain('highlight(sk.sankeyPath("rev"->"gp"->"fcf"))');
    expect(formatted).toContain("(duration 1.00s + pad 0.00s)");
    expect(formatted).not.toContain("(speech ");
  });

  it("prints (audio ...) for audioFile beats and (duration ...) for silent/timed beats in formatVideoAuditText, and reports MISSING_BEAT_DURATION for caption-only beats (Scenarios 3 & 5)", () => {
    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              { id: "silent-timed", durationSec: 2.6, pauseAfter: 0.35 },
              { id: "silent-pause", pauseAfter: 0.5 },
              {
                id: "captioned-timed",
                caption: "Captioned timed beat.",
                durationSec: 1.5,
                pauseAfter: 0.3,
              },
              {
                id: "audio-beat",
                caption: "Audio backed narration.",
                audioFile: "audio/beat.wav",
                pauseAfter: 0.3,
              },
            ],
          }),
        ],
      }),
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
      beatDurations: { "audio-beat": 1.8 },
    });
    expect(report.hasErrors).toBe(false);
    expect(report.scenes[0]?.beats[1]?.activeDurationSec).toBe(0);
    expect(report.scenes[0]?.beats[3]?.audioFile).toBe("audio/beat.wav");
    expect(report.scenes[0]?.beats[3]?.activeDurationSec).toBe(1.8);
    const text = formatVideoAuditText(report);
    expect(text).toContain('beat "silent-timed" (duration 2.60s + pad ');
    expect(text).toContain('beat "silent-pause" (duration 0.00s + pad 0.50s)');
    expect(text).toContain('beat "captioned-timed" (duration 1.50s + pad 0.30s)');
    expect(text).toContain('beat "audio-beat" (audio 1.80s + pad 0.30s)');
    expect(text).not.toContain("(speech ");

    // Caption-only beat without audioFile or durationSec emits MISSING_BEAT_DURATION (Scenario 5)
    const missingReport = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [{ id: "cap-only", caption: "Needs timing." }],
          }),
        ],
      }),
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
    });
    expect(missingReport.hasErrors).toBe(true);
    expect(missingReport.diagnostics.map((d) => d.code)).toContain("MISSING_BEAT_DURATION");
  });

  it("validates CaptionCue elements in formatSrt/formatVtt with F10Error and freezes VIDEO_PRESETS/VIDEO_AUDIT_DIAGNOSTIC_CODES", () => {
    const sparseCues: unknown[] = [];
    sparseCues.length = 1;
    const badInputs: readonly unknown[] = [
      [null],
      [{ index: 1, sceneIndex: 0, beatIndex: 0, startSec: 0, endSec: 1, text: 42 }],
      [{ index: 1, sceneIndex: 0, beatIndex: 0, startSec: 0, endSec: 1, text: "hello", id: 123 }],
      sparseCues,
    ];

    for (const bad of badInputs) {
      expect(() => {
        Reflect.apply(formatSrt, undefined, [bad]);
      }).toThrow(F10Error);
      expect(() => {
        Reflect.apply(formatVtt, undefined, [bad]);
      }).toThrow(F10Error);
    }

    expect(Object.isFrozen(VIDEO_PRESETS)).toBe(true);
    expect(Object.isFrozen(VIDEO_PRESETS["1080p"])).toBe(true);
    expect(Object.isFrozen(VIDEO_AUDIT_DIAGNOSTIC_CODES)).toBe(true);
  });

  it("formats morph transition labels (shorthand and explicit duration) and both advisory morph warnings in formatVideoAuditText (Scenario 6)", () => {
    const morphTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "p1",
          size: { width: 960, height: 540 },
          nodes: [{ id: "only-p1", kind: "box", astPath: "pages[0].root", rect: RECT }],
          spans: [],
        },
        {
          page: 2,
          pageId: "p2",
          size: { width: 960, height: 540 },
          nodes: [{ id: "shared-card", kind: "box", astPath: "pages[1].root", rect: RECT }],
          spans: [],
        },
        {
          page: 3,
          pageId: "p3",
          size: { width: 960, height: 540 },
          nodes: [{ id: "shared-card", kind: "box", astPath: "pages[2].root", rect: RECT }],
          spans: [],
        },
      ],
    };

    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            transition: "morph",
            beats: [{ id: "m0", durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "p2",
            transition: { type: "morph", durationSec: 0.8 },
            beats: [{ id: "m1", durationSec: 1.0, pauseAfter: 0.8 }],
          }),
          scene({
            pageId: "p3",
            beats: [
              {
                id: "m2",
                durationSec: 1.0,
                pauseAfter: 0.6,
                actions: [{ effect: "reveal", target: target.node("shared-card") }],
              },
            ],
          }),
        ],
      }),
      targets: morphTargets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
    });

    expect(report.hasErrors).toBe(false);
    expect(report.errorCount).toBe(0);
    expect(report.warningCount).toBe(2);
    expect(report.diagnostics.map((d) => d.code)).toEqual([
      "MORPH_NO_MATCHED_TARGETS",
      "MORPH_TARGET_HIDDEN_ON_ENTRY",
    ]);

    const formatted = formatVideoAuditText(report);
    expect(formatted).toContain("Video Audit [OK] 1280x720 @ 30fps | errors=0 warnings=2");
    expect(formatted).toContain('Scene 0 (page 1 pageId="p1", transition=morph)');
    expect(formatted).toContain('Scene 1 (page 2 pageId="p2", transition=morph(0.8s))');
    expect(formatted).toContain('Scene 2 (page 3 pageId="p3", transition=cut)');
    expect(formatted).toContain('WARN [MORPH_NO_MATCHED_TARGETS] (scene 0, pageId="p1")');
    expect(formatted).toContain(
      'WARN [MORPH_TARGET_HIDDEN_ON_ENTRY] (scene 2, beat 0, pageId="p3", target="shared-card")',
    );
  });

  it("formats morph override counts cleanly in formatVideoAuditText (Scenario 10)", () => {
    const overrideTargets: DocumentTargets = {
      pages: [
        {
          page: 1,
          pageId: "s0",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "hdr", kind: "box", astPath: "pages[0].root.children[0].node", rect: RECT },
            { id: "a", kind: "box", astPath: "pages[0].root.children[1].node", rect: RECT },
            { id: "c", kind: "box", astPath: "pages[0].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 2,
          pageId: "s1",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "hdr", kind: "box", astPath: "pages[1].root.children[0].node", rect: RECT },
            { id: "b", kind: "box", astPath: "pages[1].root.children[1].node", rect: RECT },
            { id: "d", kind: "box", astPath: "pages[1].root.children[2].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 3,
          pageId: "s2",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "hdr", kind: "box", astPath: "pages[2].root.children[0].node", rect: RECT },
            { id: "x", kind: "box", astPath: "pages[2].root.children[1].node", rect: RECT },
          ],
          spans: [],
        },
        {
          page: 4,
          pageId: "s3",
          size: { width: 960, height: 540 },
          nodes: [
            { id: "hdr", kind: "box", astPath: "pages[3].root.children[0].node", rect: RECT },
            { id: "x", kind: "box", astPath: "pages[3].root.children[1].node", rect: RECT },
          ],
          spans: [],
        },
      ],
    };

    const report = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "s0",
            transition: {
              type: "morph",
              durationSec: 0.8,
              pairs: [
                { from: "a", to: "b" },
                { from: "c", to: "d" },
              ],
              exclude: ["hdr"],
            },
            beats: [{ durationSec: 1.0, pauseAfter: 0.8 }],
          }),
          scene({
            pageId: "s1",
            transition: {
              type: "morph",
              pairs: [{ from: "b", to: "x" }],
            },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "s2",
            transition: {
              type: "morph",
              exclude: ["hdr", "x"],
            },
            beats: [{ durationSec: 1.0, pauseAfter: 0.6 }],
          }),
          scene({
            pageId: "s3",
            beats: [{ durationSec: 1.0 }],
          }),
        ],
      }),
      targets: overrideTargets,
      video: { widthPx: 1280, heightPx: 720, fps: 30 },
    });

    const text = formatVideoAuditText(report);
    expect(text).toContain(
      'Scene 0 (page 1 pageId="s0", transition=morph(0.8s, 2 pairs, 1 exclude))',
    );
    expect(text).toContain('Scene 1 (page 2 pageId="s1", transition=morph(1 pair))');
    expect(text).toContain('Scene 2 (page 3 pageId="s2", transition=morph(2 exclude))');
    expect(text).toContain('Scene 3 (page 4 pageId="s3", transition=cut)');
  });

  it("validates thresholds and video metadata upfront in both auditVideoTimeline and auditResolvedVideoTimeline without suppressing HIGH_SPEECH_PACE or leaking NaN", () => {
    const fastSpeechSb = storyboard({
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            {
              id: "fast-en",
              caption:
                "One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen",
              durationSec: 1.0,
              pauseAfter: 0.5,
            },
          ],
        }),
      ],
    });
    const validVideo = { widthPx: 1280, heightPx: 720, fps: 30 };
    const resolvedValid = resolveStoryboard(fastSpeechSb, targets, validVideo);

    // Baseline: fast English beat triggers HIGH_SPEECH_PACE
    const baseline = auditVideoTimeline({
      storyboard: fastSpeechSb,
      targets,
      video: validVideo,
    });
    expect(baseline.diagnostics.some((d) => d.code === "HIGH_SPEECH_PACE")).toBe(true);

    // Direct validateAuditThresholds acceptance & rejection
    expect(validateAuditThresholds(undefined)).toBeUndefined();
    expect(
      validateAuditThresholds({
        maxWpm: 200,
        maxCjkCharsPerMin: 350,
        maxStaticHoldSec: 6,
        targetDurationSec: 30,
        warnUnreferencedTargets: true,
      }),
    ).toEqual({
      maxWpm: 200,
      maxCjkCharsPerMin: 350,
      maxStaticHoldSec: 6,
      targetDurationSec: 30,
      warnUnreferencedTargets: true,
    });

    const invalidThresholdsCases: readonly unknown[] = [
      { maxCjkCharsPerMin: 0 },
      { maxCjkCharsPerMin: -0 },
      { maxWpm: -10 },
      { maxStaticHoldSec: Number.NaN },
      { targetDurationSec: Number.POSITIVE_INFINITY },
      { maxWpm: Number.NEGATIVE_INFINITY },
      { bogusThreshold: 120 },
      null,
      "fast",
      [],
      { warnUnreferencedTargets: "yes" },
      { warnUnreferencedTargets: 1 },
    ];
    for (const badThresholds of invalidThresholdsCases) {
      for (const fn of [
        () => {
          validateAuditThresholds(badThresholds);
        },
        () => {
          Reflect.apply(auditVideoTimeline, undefined, [
            {
              storyboard: fastSpeechSb,
              targets,
              video: validVideo,
              thresholds: badThresholds,
            },
          ]);
        },
        () => {
          Reflect.apply(auditResolvedVideoTimeline, undefined, [
            {
              resolved: resolvedValid,
              video: validVideo,
              thresholds: badThresholds,
            },
          ]);
        },
      ]) {
        let caught: unknown;
        try {
          fn();
        } catch (err: unknown) {
          caught = err;
        }
        expect(caught, JSON.stringify(badThresholds)).toBeInstanceOf(F10Error);
        if (isF10Error(caught)) {
          expect(caught.code).toBe("INVALID_VALUE");
        }
      }
    }

    // Malformed / non-finite video rejected upfront in BOTH entrypoints (never TypeError, never NaN in report.video)
    const malformedVideos: readonly unknown[] = [
      null,
      undefined,
      "1080p",
      [],
      { widthPx: 1280, heightPx: 720 },
      { widthPx: 1280, heightPx: 720, fps: 30, extra: true },
      { widthPx: "1280", heightPx: 720, fps: 30 },
      { widthPx: 1280, heightPx: 720, fps: Number.NaN },
      { widthPx: Number.POSITIVE_INFINITY, heightPx: 720, fps: 30 },
      { widthPx: 1280, heightPx: Number.NEGATIVE_INFINITY, fps: 30 },
    ];
    for (const badVideo of malformedVideos) {
      for (const fn of [
        () => {
          Reflect.apply(auditVideoTimeline, undefined, [
            { storyboard: fastSpeechSb, targets, video: badVideo },
          ]);
        },
        () => {
          Reflect.apply(auditResolvedVideoTimeline, undefined, [
            { resolved: resolvedValid, video: badVideo },
          ]);
        },
      ]) {
        let caught: unknown;
        try {
          fn();
        } catch (err: unknown) {
          caught = err;
        }
        expect(caught, String(badVideo)).toBeInstanceOf(F10Error);
        if (isF10Error(caught)) {
          expect(caught.code).toBe("INVALID_VALUE");
        }
      }
    }

    // Mismatched invalid finite video alongside resolved.videoValid === true throws F10Error("INVALID_VALUE")
    for (const mismatchedVideo of [
      { widthPx: 1280, heightPx: 720, fps: 0 },
      { widthPx: 1921, heightPx: 1080, fps: 30 },
    ]) {
      let caught: unknown;
      try {
        auditResolvedVideoTimeline({
          resolved: resolvedValid,
          video: mismatchedVideo,
        });
      } catch (err: unknown) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }

    // Finite semantically invalid video (e.g. odd widthPx: 1921 or -0) in auditVideoTimeline still collects
    // INVALID_VIDEO_CONFIG cleanly and normalizes -0 -> +0 in report.video
    const oddReport = auditVideoTimeline({
      storyboard: fastSpeechSb,
      targets,
      video: { widthPx: 1921, heightPx: 1080, fps: 30 },
    });
    expect(oddReport.hasErrors).toBe(true);
    expect(oddReport.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG")).toBe(true);
    expect(oddReport.video).toEqual({ widthPx: 1921, heightPx: 1080, fps: 30 });

    const negZeroReport = auditVideoTimeline({
      storyboard: fastSpeechSb,
      targets,
      video: { widthPx: -0, heightPx: 720, fps: 30 },
    });
    expect(negZeroReport.hasErrors).toBe(true);
    expect(negZeroReport.diagnostics.some((d) => d.code === "INVALID_VIDEO_CONFIG")).toBe(true);
    expect(Object.is(negZeroReport.video.widthPx, 0)).toBe(true);
  });
});
