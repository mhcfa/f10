/**
 * Deterministic `.srt` (SubRip) and `.vtt` (WebVTT) sidecar caption extractors
 * and formatters with Latin/CJK width-aware wrapping and monotonic millisecond clamping.
 */

import { F10Error, formatUnknownValue } from "../errors.js";
import { assertAllowedKeys, getOwnProperty, isPlainRecord, keysOf } from "../validate.js";
import { DEFAULT_SIDECAR_MAX_CHARS_PER_LINE, DEFAULT_SIDECAR_MIN_CHARS_PER_LINE } from "./spec.js";
import type { CaptionCue, SidecarFormatOptions, SolvedScene } from "./spec.js";

const SIDECAR_OPTIONS_KEYS = keysOf<SidecarFormatOptions>({ maxCharsPerLine: true });
const WEBVTT_RESERVED_ID_PREFIX_RE = /^(?:NOTE|STYLE|REGION|WEBVTT)/;

const CJK_CLOSING_PUNCT = new Set([
  "。",
  "，",
  "、",
  "；",
  "：",
  "？",
  "！",
  "）",
  "】",
  "》",
  "」",
  "』",
  "”",
  "’",
  "…",
  "—",
  ".",
  ",",
  ";",
  ":",
  "?",
  "!",
  ")",
  "]",
]);

function isWideCodePoint(cp: number): boolean {
  return (
    (cp >= 0x1100 && cp <= 0x115f) ||
    (cp >= 0x2e80 && cp <= 0x303e) ||
    (cp >= 0x3041 && cp <= 0x33ff) ||
    (cp >= 0x3400 && cp <= 0x4dbf) ||
    (cp >= 0x4e00 && cp <= 0x9fff) ||
    (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) ||
    (cp >= 0xfe10 && cp <= 0xfe19) ||
    (cp >= 0xfe30 && cp <= 0xfe6f) ||
    (cp >= 0xff01 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) ||
    (cp >= 0x20000 && cp <= 0x3ffff)
  );
}

function charDisplayWidth(ch: string): number {
  const cp = ch.codePointAt(0);
  if (cp === undefined) {
    return 0;
  }
  return isWideCodePoint(cp) ? 2 : 1;
}

function stringDisplayWidth(text: string): number {
  let width = 0;
  for (const ch of text) {
    width += charDisplayWidth(ch);
  }
  return width;
}

/** @internal */
export function validateSidecarOptions(options: unknown): number {
  if (options === undefined) {
    return DEFAULT_SIDECAR_MAX_CHARS_PER_LINE;
  }
  if (!isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", "SidecarFormatOptions must be a plain object");
  }
  assertAllowedKeys(options, SIDECAR_OPTIONS_KEYS, "SidecarFormatOptions");
  const rawMax = getOwnProperty(options, "maxCharsPerLine");
  if (rawMax === undefined) {
    return DEFAULT_SIDECAR_MAX_CHARS_PER_LINE;
  }
  if (
    typeof rawMax !== "number" ||
    !Number.isSafeInteger(rawMax) ||
    rawMax < DEFAULT_SIDECAR_MIN_CHARS_PER_LINE
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `maxCharsPerLine must be an integer >= ${DEFAULT_SIDECAR_MIN_CHARS_PER_LINE}, got ${formatUnknownValue(rawMax)}`,
    );
  }
  return rawMax;
}

function isSafeVttCueId(id: string): boolean {
  const trimmedId = id.trim();
  return (
    trimmedId.length > 0 &&
    !id.includes("-->") &&
    !id.includes("\n") &&
    !id.includes("\r") &&
    !id.includes("\0") &&
    !WEBVTT_RESERVED_ID_PREFIX_RE.test(trimmedId)
  );
}

interface WrapToken {
  readonly text: string;
  readonly width: number;
  readonly spaceBefore: boolean;
}

function tokenizeLineForWrap(line: string): readonly WrapToken[] {
  const tokens: WrapToken[] = [];
  let pendingSpace = false;
  let latinBuf = "";

  const flushLatin = (): void => {
    if (latinBuf.length > 0) {
      tokens.push({
        text: latinBuf,
        width: stringDisplayWidth(latinBuf),
        spaceBefore: pendingSpace && tokens.length > 0,
      });
      latinBuf = "";
      pendingSpace = false;
    }
  };

  for (const ch of line) {
    if (ch === " " || ch === "\t") {
      flushLatin();
      pendingSpace = true;
      continue;
    }
    const w = charDisplayWidth(ch);
    if (w === 2) {
      flushLatin();
      // Attach closing punctuation to previous token when possible to avoid leading punctuation on wrapped lines
      if (CJK_CLOSING_PUNCT.has(ch) && tokens.length > 0 && !pendingSpace) {
        const last = tokens[tokens.length - 1];
        if (last !== undefined) {
          tokens[tokens.length - 1] = {
            text: last.text + ch,
            width: last.width + w,
            spaceBefore: last.spaceBefore,
          };
          continue;
        }
      }
      tokens.push({
        text: ch,
        width: w,
        spaceBefore: pendingSpace && tokens.length > 0,
      });
      pendingSpace = false;
    } else if (
      CJK_CLOSING_PUNCT.has(ch) &&
      latinBuf.length === 0 &&
      tokens.length > 0 &&
      !pendingSpace
    ) {
      const last = tokens[tokens.length - 1];
      if (last !== undefined) {
        tokens[tokens.length - 1] = {
          text: last.text + ch,
          width: last.width + w,
          spaceBefore: last.spaceBefore,
        };
      }
    } else {
      latinBuf += ch;
    }
  }
  flushLatin();

  return tokens;
}

function wrapSingleLine(line: string, maxCols: number): readonly string[] {
  const trimmed = line.replace(/[ \t]+/g, " ").trim();
  if (trimmed.length === 0) {
    return [];
  }
  if (stringDisplayWidth(trimmed) <= maxCols) {
    return [trimmed];
  }

  const tokens = tokenizeLineForWrap(trimmed);
  const out: string[] = [];
  let current = "";
  let currentWidth = 0;

  for (const tok of tokens) {
    if (current.length === 0) {
      current = tok.text;
      currentWidth = tok.width;
      continue;
    }
    const sep = tok.spaceBefore ? " " : "";
    const sepW = tok.spaceBefore ? 1 : 0;
    if (currentWidth + sepW + tok.width <= maxCols) {
      current += sep + tok.text;
      currentWidth += sepW + tok.width;
    } else {
      out.push(current);
      current = tok.text;
      currentWidth = tok.width;
    }
  }
  if (current.length > 0) {
    out.push(current);
  }
  return out;
}

function wrapCueText(text: string, maxCols: number): readonly string[] {
  const lines: string[] = [];
  for (const rawLine of text.split(/\r\n|\r|\n/)) {
    const wrapped = wrapSingleLine(rawLine, maxCols);
    for (const l of wrapped) {
      if (l.length > 0) {
        lines.push(l);
      }
    }
  }
  return lines;
}

function assertFiniteCueTimestamp(
  value: unknown,
  field: "startSec" | "endSec",
  cueIdx: number,
): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new F10Error(
      "INVALID_VALUE",
      `cue[${cueIdx}].${field} must be a finite number, got ${formatUnknownValue(value)}`,
    );
  }
  return value;
}

function escapeVttLine(line: string): string {
  return line.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function formatTimestampMs(totalMs: number, decimalSep: "," | "."): string {
  const clamped = Math.max(0, Math.round(totalMs));
  const ms = clamped % 1000;
  const totalSec = Math.floor(clamped / 1000);
  const sec = totalSec % 60;
  const totalMin = Math.floor(totalSec / 60);
  const min = totalMin % 60;
  const hrs = Math.floor(totalMin / 60);

  const hh = String(hrs).padStart(2, "0");
  const mm = String(min).padStart(2, "0");
  const ss = String(sec).padStart(2, "0");
  const mmm = String(ms).padStart(3, "0");
  return `${hh}:${mm}:${ss}${decimalSep}${mmm}`;
}

function assertCaptionCueArray(
  cues: readonly CaptionCue[],
  fnName: "formatSrt" | "formatVtt",
): void {
  if (!Array.isArray(cues)) {
    throw new F10Error(
      "INVALID_VALUE",
      `${fnName} expects an array of CaptionCue entries, got ${formatUnknownValue(cues)}`,
    );
  }
}

/**
 * Extracts ordered 1-based `CaptionCue` entries from a solved timeline for every beat with
 * non-empty `captionText`.
 */
export function extractCaptionCues(timeline: {
  readonly scenes: readonly SolvedScene[];
}): readonly CaptionCue[] {
  const cues: CaptionCue[] = [];
  let cueIndex = 1;

  for (const scene of timeline.scenes) {
    for (const beat of scene.beats) {
      if (beat.captionText === undefined || beat.captionText.trim().length === 0) {
        continue;
      }
      const startSec = beat.startSec;
      const clippedEnd = Math.min(beat.endSec, scene.transitionStartSec);
      const endSec = clippedEnd > startSec ? clippedEnd : beat.endSec;
      cues.push({
        index: cueIndex,
        ...(beat.beatId !== undefined ? { id: beat.beatId } : {}),
        sceneIndex: scene.sceneIndex,
        beatIndex: beat.beatIndex,
        startSec,
        endSec,
        text: beat.captionText,
      });
      cueIndex += 1;
    }
  }

  return cues;
}

function validateCaptionCue(
  rawCue: unknown,
  cueIndex: number,
  cues: readonly CaptionCue[],
): {
  readonly startSec: number;
  readonly endSec: number;
  readonly text: string;
  readonly id?: string;
} {
  if (!Object.hasOwn(cues, cueIndex) || !isPlainRecord(rawCue)) {
    throw new F10Error("INVALID_VALUE", `caption cue[${cueIndex}] must be a plain object`);
  }
  const startSec = assertFiniteCueTimestamp(
    getOwnProperty(rawCue, "startSec"),
    "startSec",
    cueIndex,
  );
  const endSec = assertFiniteCueTimestamp(getOwnProperty(rawCue, "endSec"), "endSec", cueIndex);
  const rawText = getOwnProperty(rawCue, "text");
  if (typeof rawText !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      `caption cue[${cueIndex}].text must be a string, got ${formatUnknownValue(rawText)}`,
    );
  }
  const rawId = getOwnProperty(rawCue, "id");
  if (rawId !== undefined && typeof rawId !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      `caption cue[${cueIndex}].id must be a string, got ${formatUnknownValue(rawId)}`,
    );
  }
  return {
    startSec,
    endSec,
    text: rawText,
    ...(rawId !== undefined ? { id: rawId } : {}),
  };
}

/**
 * Formats an array of `CaptionCue` entries into deterministic SubRip (`.srt`) text.
 * Returns `""` when zero cues exist.
 */
export function formatSrt(cues: readonly CaptionCue[], options?: SidecarFormatOptions): string {
  const maxCols = validateSidecarOptions(options);
  assertCaptionCueArray(cues, "formatSrt");

  const blocks: string[] = [];
  let prevEndMs = 0;
  let seq = 1;

  for (let i = 0; i < cues.length; i += 1) {
    const cue = validateCaptionCue(cues[i], i, cues);
    const lines = wrapCueText(cue.text, maxCols);
    if (lines.length === 0) {
      continue;
    }
    const rawStartMs = Math.max(0, Math.round(cue.startSec * 1000));
    const rawEndMs = Math.max(0, Math.round(cue.endSec * 1000));
    const startMs = Math.max(rawStartMs, prevEndMs);
    const endMs = Math.max(rawEndMs, startMs + 1);
    prevEndMs = endMs;

    blocks.push(
      `${seq}\n${formatTimestampMs(startMs, ",")} --> ${formatTimestampMs(endMs, ",")}\n${lines.join("\n")}`,
    );
    seq += 1;
  }

  if (blocks.length === 0) {
    return "";
  }
  return `${blocks.join("\n\n")}\n`;
}

/**
 * Formats an array of `CaptionCue` entries into deterministic WebVTT (`.vtt`) text
 * with `&`/`<`/`>` escaping (preventing `-->` injection). Returns `"WEBVTT\n"` when zero cues exist.
 */
export function formatVtt(cues: readonly CaptionCue[], options?: SidecarFormatOptions): string {
  const maxCols = validateSidecarOptions(options);
  assertCaptionCueArray(cues, "formatVtt");

  const blocks: string[] = [];
  let prevEndMs = 0;

  for (let i = 0; i < cues.length; i += 1) {
    const cue = validateCaptionCue(cues[i], i, cues);
    const lines = wrapCueText(cue.text, maxCols).map(escapeVttLine);
    if (lines.length === 0) {
      continue;
    }
    const rawStartMs = Math.max(0, Math.round(cue.startSec * 1000));
    const rawEndMs = Math.max(0, Math.round(cue.endSec * 1000));
    const startMs = Math.max(rawStartMs, prevEndMs);
    const endMs = Math.max(rawEndMs, startMs + 1);
    prevEndMs = endMs;

    const timing = `${formatTimestampMs(startMs, ".")} --> ${formatTimestampMs(endMs, ".")}`;
    const safeId = cue.id !== undefined && isSafeVttCueId(cue.id) ? cue.id : undefined;

    blocks.push(
      safeId !== undefined
        ? `${safeId}\n${timing}\n${lines.join("\n")}`
        : `${timing}\n${lines.join("\n")}`,
    );
  }

  if (blocks.length === 0) {
    return "WEBVTT\n";
  }
  return `WEBVTT\n\n${blocks.join("\n\n")}\n`;
}
