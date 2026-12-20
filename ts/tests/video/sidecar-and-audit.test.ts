import { describe, expect, it } from "vitest";

import type { DocumentTargets } from "../../src/audit.js";
import { F10Error, isF10Error } from "../../src/errors.js";
import { auditVideoTimeline, buildCaptionCheckRequest } from "../../src/video/audit.js";
import {
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  formatSrt,
  formatVideoAuditText,
  formatVtt,
  isVideoAuditDiagnosticCode,
  scene,
  storyboard,
  target,
} from "../../src/video/index.js";
import type { CaptionCue, TextFillCheckReport, VideoAuditReport } from "../../src/video/index.js";
import { extractCaptionCues } from "../../src/video/sidecar.js";
import { solveVideoTimeline } from "../../src/video/timeline.js";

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
          {
            id: "cap-slot",
            kind: "box",
            astPath: "cap-slot",
            rect: { x: 0, y: 486, width: 960, height: 54 },
            textFillSlot: {
              innerRect: { x: 24, y: 492, width: 912, height: 42 },
              childId: "cap-text",
            },
          },
          {
            id: "cap-text",
            kind: "text",
            astPath: "cap-slot.child",
            rect: { x: 24, y: 492, width: 912, height: 42 },
          },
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
      },
      {
        page: 2,
        pageId: "p2",
        size: { width: 960, height: 540 },
        nodes: [
          { id: "p2-title", kind: "text", astPath: "p2-title", rect: RECT },
          {
            id: "cap-slot-p2",
            kind: "box",
            astPath: "cap-slot-p2",
            rect: { x: 0, y: 486, width: 960, height: 54 },
            textFillSlot: {
              innerRect: { x: 24, y: 492, width: 912, height: 42 },
            },
          },
        ],
      },
      {
        page: 3,
        pageId: "unreferenced-page",
        size: { width: 960, height: 540 },
        nodes: [{ id: "should-not-warn", kind: "box", astPath: "p3-box", rect: RECT }],
      },
    ],
  };
}

describe(".srt and .vtt sidecar formatting (Scenario 8)", () => {
  const targets = makeAuditTargets();

  it("produces valid monotonic SubRip and WebVTT with Latin/CJK wrapping, escaping, and silent/none omission", () => {
    const sb = storyboard({
      captions: { mode: "sidecar" },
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
          captions: { mode: "none" },
          beats: [
            {
              id: "b4-none-scene",
              caption: "Must be omitted because scene mode is none",
              durationSec: 1.0,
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
    expect(srt).not.toContain("Must be omitted");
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
    expect(vtt).not.toContain("Must be omitted");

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
});

describe("temporal audit, TextFillCheckReport integration & text/JSON formatters (Scenario 6 & 7)", () => {
  const targets = makeAuditTargets();

  it("enumerates all 21 VIDEO_AUDIT_DIAGNOSTIC_CODES and validates via isVideoAuditDiagnosticCode", () => {
    expect(VIDEO_AUDIT_DIAGNOSTIC_CODES).toHaveLength(21);
    for (const code of VIDEO_AUDIT_DIAGNOSTIC_CODES) {
      expect(isVideoAuditDiagnosticCode(code)).toBe(true);
    }
    expect(isVideoAuditDiagnosticCode("TRANSITION_CAPTION_MODE_MISMATCH")).toBe(false);
    expect(isVideoAuditDiagnosticCode("NOT_A_CODE")).toBe(false);
    expect(isVideoAuditDiagnosticCode(123)).toBe(false);
  });

  it("builds TextFillCheckRequest across slot/sidecar/per-scene overrides, inherits maxLines (default 2), and skips invalid slots cleanly", () => {
    const sb = storyboard({
      captions: { mode: "sidecar" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [{ id: "sidecar-only", caption: "Sidecar cue" }],
        }),
        scene({
          pageId: "p2",
          captions: { mode: "slot", target: "cap-slot-p2", maxLines: 3 },
          beats: [
            { id: "slot-cue", caption: "Visible slot cue" },
            { id: "silent-beat", pauseAfter: 0.5 },
          ],
        }),
      ],
    });

    const req = buildCaptionCheckRequest(sb, targets);
    expect(req).toEqual({
      maxLines: 2,
      entries: [
        {
          id: "slot-cue",
          page: 2,
          target: "cap-slot-p2",
          text: "Visible slot cue",
          maxLines: 3,
        },
      ],
    });

    // Storyboard-level maxLines inherits, omitted defaults to 2, and invalid pages / non-slot targets are skipped cleanly
    const mixedSb = storyboard({
      captions: { mode: "slot", target: "cap-slot" },
      scenes: [
        scene({
          pageId: "p1",
          beats: [{ id: "default-max-lines", caption: "Uses default 2 lines" }],
        }),
        scene({
          pageId: "p1",
          captions: { target: "hero" }, // box without textFillSlot -> skipped cleanly
          beats: [{ id: "non-slot-skipped", caption: "Skipped" }],
        }),
        scene({
          pageId: "missing-page",
          beats: [{ id: "missing-page-skipped", caption: "Skipped" }],
        }),
      ],
    });
    expect(buildCaptionCheckRequest(mixedSb, targets)).toEqual({
      maxLines: 2,
      entries: [
        {
          id: "default-max-lines",
          page: 1,
          target: "cap-slot",
          text: "Uses default 2 lines",
        },
      ],
    });

    // Storyboard-level maxLines inherited by scene unless overridden
    const inheritedSb = storyboard({
      captions: { mode: "slot", target: "cap-slot", maxLines: 4 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [{ id: "inherited", caption: "Inherits 4" }],
        }),
        scene({
          pageId: "p2",
          captions: { target: "cap-slot-p2", maxLines: 1 },
          beats: [{ id: "overridden", caption: "Overrides to 1" }],
        }),
      ],
    });
    expect(buildCaptionCheckRequest(inheritedSb, targets)).toEqual({
      maxLines: 4,
      entries: [
        { id: "inherited", page: 1, target: "cap-slot", text: "Inherits 4" },
        {
          id: "overridden",
          page: 2,
          target: "cap-slot-p2",
          text: "Overrides to 1",
          maxLines: 1,
        },
      ],
    });

    // All-sidecar (including omitted captions) returns undefined
    const omittedCaptions = storyboard({
      scenes: [scene({ pageId: "p1", beats: [{ caption: "Defaults to sidecar" }] })],
    });
    expect(buildCaptionCheckRequest(omittedCaptions, targets)).toBeUndefined();

    // Only invalid non-slot targets returns undefined
    const onlyInvalidSlot = storyboard({
      captions: { mode: "slot", target: "hero" },
      scenes: [scene({ pageId: "p1", beats: [{ caption: "Invalid slot" }] })],
    });
    expect(buildCaptionCheckRequest(onlyInvalidSlot, targets)).toBeUndefined();
  });

  it("distinguishes advisory warnings (hasErrors: false) from hard errors (CAPTION_OVERFLOW, CAPTION_MISSING_GLYPH) and formats text deterministically", () => {
    // 1. Advisory-warnings-only storyboard -> hasErrors MUST be false!
    const warnSb = storyboard({
      targetDurationSec: 5.0,
      captions: { mode: "slot", target: "cap-slot", fit: "fixed" },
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
          captions: { mode: "none" }, // fade from slot -> none is valid with zero TRANSITION_CAPTION_MODE_MISMATCH
          beats: [
            {
              id: "end-beat",
              pauseAfter: 0.5,
              actions: [
                { effect: "reveal", target: target.node("p2-title") },
                { effect: "reveal", target: target.node("cap-slot-p2") },
              ],
            },
          ],
        }),
      ],
    });

    const captionWarnings: TextFillCheckReport = {
      hasErrors: false,
      errorCount: 0,
      warningCount: 1,
      entries: [
        {
          entryIndex: 0,
          entryId: "fast-beat",
          lineCount: 3,
          overflowsBox: false,
          missingGlyphCount: 0,
        },
      ],
      diagnostics: [
        {
          code: "LINE_LIMIT_EXCEEDED",
          severity: "warning",
          entryIndex: 0,
          entryId: "fast-beat",
          lineCount: 3,
          message: "text wraps to 3 lines, exceeding maxLines (2)",
        },
      ],
    };

    const warnReport = auditVideoTimeline({
      storyboard: warnSb,
      targets,
      video: { widthPx: 1280, heightPx: 720, fps: 10 },
      captionReport: captionWarnings,
    });

    expect(warnReport.hasErrors).toBe(false);
    expect(warnReport.errorCount).toBe(0);
    expect(warnReport.scenes[0]?.captionMode).toBe("slot");
    expect(warnReport.scenes[0]?.captionTarget).toBe("cap-slot");
    expect(warnReport.scenes[1]?.captionMode).toBe("none");
    expect(warnReport.scenes[1]?.captionTarget).toBeUndefined();
    const warnCodes = new Set(warnReport.diagnostics.map((d) => d.code));
    expect(warnCodes).toEqual(
      new Set([
        "UNREFERENCED_TARGET",
        "CAPTION_LINE_LIMIT_EXCEEDED",
        "HIGH_SPEECH_PACE",
        "LONG_STATIC_HOLD",
        "DURATION_BUDGET_EXCEEDED",
        "ACTION_EXCEEDS_BEAT",
        "ATTENTION_BEFORE_ENTRANCE",
      ]),
    );
    // cap-slot AND its named child cap-text are marked referenced; only unused-on-p1 remains unreferenced
    expect(warnReport.unreferencedTargets).toEqual([{ pageId: "p1", nodeId: "unused-on-p1" }]);

    // Verify text formatting
    const text = formatVideoAuditText(warnReport);
    expect(text).toContain("Video Audit [OK] 1280x720 @ 10fps");
    expect(text).toContain("captions=slot(cap-slot)");
    expect(text).toContain("Timeline:");
    expect(text).toContain('beat "fast-beat"');
    expect(text).toContain("WARN [HIGH_SPEECH_PACE]");
    expect(text).toContain("WARN [LONG_STATIC_HOLD]");

    // 2. Hard errors: odd canvas width, finalPause < transitionDuration, CAPTION_MISSING_GLYPH, CAPTION_OVERFLOW -> hasErrors: true!
    const errSb = storyboard({
      captions: { mode: "slot", target: "cap-slot" },
      scenes: [
        scene({
          pageId: "p1",
          transition: { type: "fade", durationSec: 0.5 },
          beats: [{ id: "b-err", caption: "Hi", durationSec: 1.0, pauseAfter: 0.2 }],
        }),
        scene({
          pageId: "p2",
          captions: { mode: "none" },
          beats: [{ id: "b-ok", pauseAfter: 0.5 }],
        }),
      ],
    });
    const captionErrReport: TextFillCheckReport = {
      hasErrors: true,
      errorCount: 2,
      warningCount: 0,
      entries: [
        {
          entryIndex: 0,
          entryId: "b-err",
          lineCount: 3,
          overflowsBox: true,
          missingGlyphCount: 1,
        },
      ],
      diagnostics: [
        {
          code: "MISSING_GLYPH",
          severity: "error",
          entryIndex: 0,
          entryId: "b-err",
          lineCount: 3,
          message: "missing glyph U+4E2D",
        },
        {
          code: "OVERFLOW",
          severity: "error",
          entryIndex: 0,
          entryId: "b-err",
          lineCount: 3,
          message: "text overflows slot inner box",
        },
      ],
    };

    const errReport = auditVideoTimeline({
      storyboard: errSb,
      targets,
      video: { widthPx: 1921, heightPx: 1080, fps: 30 },
      captionReport: captionErrReport,
    });
    expect(errReport.hasErrors).toBe(true);
    expect(errReport.errorCount).toBe(4);
    const errCodes = new Set(
      errReport.diagnostics.filter((d) => d.severity === "error").map((d) => d.code),
    );
    expect(errCodes).toEqual(
      new Set([
        "INVALID_VIDEO_CONFIG",
        "INVALID_TRANSITION_DURATION",
        "CAPTION_MISSING_GLYPH",
        "CAPTION_OVERFLOW",
      ]),
    );
    expect(formatVideoAuditText(errReport)).toContain("Video Audit [FAIL]");
    expect(formatVideoAuditText(errReport)).toContain("ERROR [CAPTION_MISSING_GLYPH]");
    expect(formatVideoAuditText(errReport)).toContain("ERROR [CAPTION_OVERFLOW]");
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
      defaultCaptionMode: "sidecar",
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
          captionMode: "sidecar",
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
              speechDurationSec: 0,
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
        },
      ],
    };
    const report = auditVideoTimeline({
      storyboard: storyboard({
        captions: { mode: "sidecar" },
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              {
                id: "z0",
                caption: "Zooming into the focus card.",
                durationSec: 1.0,
                pauseAfter: 0.2,
                actions: [{ effect: "zoom", target: target.node("focus-card"), durationSec: 0.6 }],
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
    expect(report.scenes[0]?.beats[0]?.actions).toEqual(["zoom(focus-card)"]);
    expect(report.scenes[0]?.beats[1]?.actions).toEqual(["zoom(rect:100,100,300x180)"]);
    expect(report.diagnostics.some((d) => d.code === "ACTION_EXCEEDS_BEAT")).toBe(true);
    const formatted = formatVideoAuditText(report);
    expect(formatted).toContain("zoom(focus-card)");
    expect(formatted).toContain("zoom(rect:100,100,300x180)");
    expect(formatted).toContain("ACTION_EXCEEDS_BEAT");
  });
});
