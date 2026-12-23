/**
 * Deterministic pronunciation dictionary expansion, beat speech resolution,
 * and shared Latin/CJK speech-unit counting for duration estimation & pace auditing.
 */

import { F10Error } from "../errors.js";
import { normalizeZero } from "./easing.js";
import { ESTIMATE_CJK_CPM, ESTIMATE_LATIN_WPM } from "./spec.js";
import type { BeatSpec, ResolvedBeatSpeech, StoryboardSpec } from "./spec.js";

const ASCII_WORD_CHAR_RE = /^[A-Za-z0-9_]$/;
const REGEX_META_RE = /[.*+?^${}()|[\]\\]/g;
const CJK_CHAR_RE = /\p{Script=Han}|\p{Script=Hiragana}|\p{Script=Katakana}|\p{Script=Hangul}/gu;
const NON_CJK_WORD_RE = /[\p{L}\p{N}]+(?:['’.-][\p{L}\p{N}]+)*/gu;
const HORIZONTAL_WS_RE = /[ \t]+/g;
const ALL_WS_RE = /\s+/g;

export interface SpeechUnitCounts {
  readonly wordCount: number;
  readonly cjkCount: number;
}

/** Canonical deterministic lookup key for a beat across durations, speech, and caption checks. */
export function beatKey(sceneIndex: number, beatIndex: number, beatId?: string): string {
  return beatId !== undefined && beatId.length > 0
    ? beatId
    : `scene-${sceneIndex}.beat-${beatIndex}`;
}

function escapeRegexLiteral(text: string): string {
  return text.replace(REGEX_META_RE, "\\$&");
}

function compareKeysLongestFirst(a: string, b: string): number {
  if (b.length !== a.length) {
    return b.length - a.length;
  }
  return a < b ? -1 : a > b ? 1 : 0;
}

/**
 * Normalizes visual caption text while preserving intentional `\n` line breaks:
 * trims and collapses horizontal whitespace per line, returning `undefined` if empty.
 */
function normalizeCaptionText(raw: string): string | undefined {
  const lines = raw.split("\n").map((line) => line.replace(HORIZONTAL_WS_RE, " ").trim());
  const normalized = lines.join("\n").trim();
  return normalized.length > 0 ? normalized : undefined;
}

/**
 * Normalizes spoken text by collapsing all whitespace sequences (`\s+`) to a single ASCII space
 * and trimming ends, returning `undefined` if empty.
 */
function normalizeSpokenText(raw: string): string | undefined {
  const normalized = raw.replace(ALL_WS_RE, " ").trim();
  return normalized.length > 0 ? normalized : undefined;
}

/**
 * Expands `pronunciations` in a single simultaneous pass sorted by descending UTF-16 key length
 * then ascending code-unit order.
 *
 * Enforces ASCII word boundaries (`(?<![A-Za-z0-9_])` / `(?![A-Za-z0-9_])`) only on edges that
 * start or end with an ASCII word character, escapes all regex metacharacters, replaces via a
 * `Map` callback (immune to `$&`/`$1` traps and prototype keys), and rejects empty `""` keys.
 */
export function expandPronunciations(
  text: string,
  pronunciations?: Readonly<Record<string, string>>,
): string {
  if (pronunciations === undefined) {
    return text;
  }

  const keys = Object.keys(pronunciations);
  if (keys.length === 0) {
    return text;
  }

  const map = new Map<string, string>();
  for (const key of keys) {
    if (key.length === 0) {
      throw new F10Error("INVALID_VALUE", "pronunciations key must not be empty", {
        astPath: 'pronunciations[""]',
      });
    }
    const rawValue: unknown = Reflect.get(pronunciations, key);
    if (typeof rawValue !== "string") {
      throw new F10Error("INVALID_VALUE", `pronunciations value for "${key}" must be a string`);
    }
    map.set(key, rawValue);
  }

  const sortedKeys = keys.toSorted(compareKeysLongestFirst);
  const parts: string[] = [];
  for (const key of sortedKeys) {
    const escaped = escapeRegexLiteral(key);
    const firstChar = key.charAt(0);
    const lastChar = key.charAt(key.length - 1);
    const prefix = ASCII_WORD_CHAR_RE.test(firstChar) ? "(?<![A-Za-z0-9_])" : "";
    const suffix = ASCII_WORD_CHAR_RE.test(lastChar) ? "(?![A-Za-z0-9_])" : "";
    parts.push(`${prefix}${escaped}${suffix}`);
  }

  const pattern = new RegExp(parts.join("|"), "g");
  return text.replace(pattern, (matched) => map.get(matched) ?? matched);
}

/**
 * Resolves a single beat's visual `captionText` and normalized `spokenText`.
 *
 * When `beat.say` is provided, it serves as a verbatim author escape hatch (whitespace-normalized
 * only; `pronunciations` is not re-applied). Otherwise `beat.caption` is expanded via
 * `pronunciations` and whitespace-normalized.
 */
export function resolveBeatSpeech(
  beat: BeatSpec,
  pronunciations?: Readonly<Record<string, string>>,
): { readonly captionText?: string; readonly spokenText?: string } {
  const captionText = beat.caption !== undefined ? normalizeCaptionText(beat.caption) : undefined;

  let spokenText: string | undefined;
  if (beat.say !== undefined) {
    spokenText = normalizeSpokenText(beat.say);
  } else if (captionText !== undefined) {
    const collapsed = normalizeSpokenText(captionText);
    if (collapsed !== undefined) {
      const expanded = expandPronunciations(collapsed, pronunciations);
      spokenText = normalizeSpokenText(expanded);
    }
  }

  if (captionText !== undefined && spokenText !== undefined) {
    return { captionText, spokenText };
  }
  if (captionText !== undefined) {
    return { captionText };
  }
  if (spokenText !== undefined) {
    return { spokenText };
  }
  return {};
}

/** Resolves speech and visual captions deterministically for every beat in a storyboard. */
export function resolveStoryboardSpeech(storyboard: StoryboardSpec): readonly ResolvedBeatSpeech[] {
  // Validate pronunciation dictionary keys upfront even if no beat triggers expansion.
  if (storyboard.pronunciations !== undefined) {
    expandPronunciations("", storyboard.pronunciations);
  }

  const out: ResolvedBeatSpeech[] = [];
  for (let sceneIndex = 0; sceneIndex < storyboard.scenes.length; sceneIndex += 1) {
    const scene = storyboard.scenes[sceneIndex];
    if (scene === undefined) {
      continue;
    }
    for (let beatIndex = 0; beatIndex < scene.beats.length; beatIndex += 1) {
      const currentBeat = scene.beats[beatIndex];
      if (currentBeat === undefined) {
        continue;
      }
      const speech = resolveBeatSpeech(currentBeat, storyboard.pronunciations);
      const key = beatKey(sceneIndex, beatIndex, currentBeat.id);
      const entry: ResolvedBeatSpeech = {
        sceneIndex,
        beatIndex,
        beatKey: key,
        ...(currentBeat.id !== undefined ? { beatId: currentBeat.id } : {}),
        ...(speech.captionText !== undefined ? { captionText: speech.captionText } : {}),
        ...(speech.spokenText !== undefined ? { spokenText: speech.spokenText } : {}),
      };
      out.push(entry);
    }
  }
  return out;
}

/**
 * Shared Latin-word and CJK-character counter used by both `estimateSpeechDurationSec`
 * and `auditVideoTimeline`'s `HIGH_SPEECH_PACE` check.
 */
export function countSpeechUnits(spokenText: string): SpeechUnitCounts {
  const cjkMatches = spokenText.match(CJK_CHAR_RE);
  const cjkCount = cjkMatches !== null ? cjkMatches.length : 0;
  const withoutCjk = cjkCount > 0 ? spokenText.replace(CJK_CHAR_RE, " ") : spokenText;
  const wordMatches = withoutCjk.match(NON_CJK_WORD_RE);
  const wordCount = wordMatches !== null ? wordMatches.length : 0;
  return { wordCount, cjkCount };
}

/**
 * Deterministic speech duration estimator for dry-run tests (`150` Latin WPM / `250` CJK CPM).
 */
export function estimateSpeechDurationSec(spokenText: string, speed = 1.0): number {
  if (typeof speed !== "number" || !Number.isFinite(speed) || speed <= 0) {
    throw new F10Error("INVALID_VALUE", `speech speed (${String(speed)}) must be finite and > 0`);
  }
  const normalized = normalizeSpokenText(spokenText);
  if (normalized === undefined) {
    return 0;
  }
  const { wordCount, cjkCount } = countSpeechUnits(normalized);
  if (wordCount === 0 && cjkCount === 0) {
    return normalizeZero((1 / ESTIMATE_LATIN_WPM) * (60 / speed));
  }
  const baseSec = (wordCount / ESTIMATE_LATIN_WPM + cjkCount / ESTIMATE_CJK_CPM) * 60;
  return normalizeZero(baseSec / speed);
}
