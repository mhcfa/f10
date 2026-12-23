/**
 * Compact beat-key, caption normalization, and Latin/CJK speech-unit counting helpers
 * shared across builders, resolver, timeline solver, beat audio loading, and pace auditing.
 */

const CJK_CHAR_RE = /\p{Script=Han}|\p{Script=Hiragana}|\p{Script=Katakana}|\p{Script=Hangul}/gu;
const NON_CJK_WORD_RE = /[\p{L}\p{N}]+(?:['’.-][\p{L}\p{N}]+)*/gu;
const HORIZONTAL_WS_RE = /[ \t]+/g;

export interface SpeechUnitCounts {
  readonly wordCount: number;
  readonly cjkCount: number;
}

/** Canonical deterministic lookup key for a beat across durations, audio loading, and auditing. */
export function beatKey(sceneIndex: number, beatIndex: number, beatId?: string): string {
  return beatId !== undefined && beatId.length > 0
    ? beatId
    : `scene-${sceneIndex}.beat-${beatIndex}`;
}

/**
 * Normalizes visual caption text while preserving intentional `\n` line breaks:
 * trims and collapses horizontal whitespace per line, returning `undefined` if empty.
 */
export function normalizeCaptionText(raw: string): string | undefined {
  const lines = raw.split("\n").map((line) => line.replace(HORIZONTAL_WS_RE, " ").trim());
  const normalized = lines.join("\n").trim();
  return normalized.length > 0 ? normalized : undefined;
}

/**
 * Shared Latin-word and CJK-character counter used by `auditVideoTimeline`'s
 * `HIGH_SPEECH_PACE` check against `captionText` and `activeDurationSec`.
 */
export function countSpeechUnits(text: string): SpeechUnitCounts {
  const cjkMatches = text.match(CJK_CHAR_RE);
  const cjkCount = cjkMatches !== null ? cjkMatches.length : 0;
  const withoutCjk = cjkCount > 0 ? text.replace(CJK_CHAR_RE, " ") : text;
  const wordMatches = withoutCjk.match(NON_CJK_WORD_RE);
  const wordCount = wordMatches !== null ? wordMatches.length : 0;
  return { wordCount, cjkCount };
}
