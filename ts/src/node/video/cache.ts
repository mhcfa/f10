/**
 * Deterministic SHA-256 content-hash audio cache (`.f10-cache/tts/`) and storyboard audio
 * resolver storing self-describing single-file `.wav` entries (with an embedded `f10m` RIFF
 * metadata chunk) via lock-free atomic commits, bounded concurrency, in-flight hash
 * deduplication, strict `--offline` fail-fast, and fresh disk loading for pre-recorded WAVs.
 */

import { createHash, randomUUID } from "node:crypto";
import { link, mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

import { F10Error, describeError, formatUnknownValue } from "../../errors.js";
import {
  assertAllowedKeys,
  assertOptionalBaseDir,
  assertPlainOptions,
  getOwnProperty,
  isPlainRecord,
  keysOf,
} from "../../validate.js";
import { normalizeStoryboardSpec, normalizeVoiceSpec } from "../../video/builders.js";
import { normalizeZero } from "../../video/easing.js";
import { beatKey, resolveBeatSpeech } from "../../video/pronunciation.js";
import { DEFAULT_GEMINI_TTS_MODEL, DEFAULT_VOICE_SPEED } from "../../video/spec.js";
import type { StoryboardSpec, VoiceSpec } from "../../video/spec.js";
import { VideoError, getErrnoCode, isVideoError } from "./errors.js";
import {
  DEFAULT_ELEVENLABS_TTS_MODEL,
  DEFAULT_OPENAI_BASE_URL,
  DEFAULT_OPENAI_TTS_MODEL,
  createDefaultTtsSynthesizer,
  normalizeHttpBaseUrl,
  resolvePrerecordedAudioPath,
  validateTtsOptions,
} from "./tts.js";
import type { TtsSynthesizeOptions, TtsSynthesizer } from "./tts.js";
import {
  DEFAULT_TRIM_OPTIONS,
  appendWavChunk,
  encodeWavPcm16,
  measureClipRmsDbfs,
  parseWav,
  parseWavHeaderWithChunk,
  trimAndLevelWav,
} from "./wav.js";

const TTS_CACHE_SCHEMA_VERSION = 1 as const;
export const TTS_CACHE_METADATA_CHUNK_ID = "f10m";
export const DEFAULT_TTS_CACHE_SUBDIR = ".f10-cache/tts";
const DEFAULT_TTS_CONCURRENCY = 4;
const DEFAULT_GEMINI_TTS_CONCURRENCY = 2;

const UTF8_STRICT_DECODER = new TextDecoder("utf-8", { fatal: true });
const HARDLINK_FALLBACK_ERRNO_CODES: ReadonlySet<string> = new Set([
  "EXDEV",
  "EPERM",
  "EACCES",
  "ENOTSUP",
  "ENOSYS",
  "EOPNOTSUPP",
  "EMLINK",
]);

export type SynthesisVoiceSpec = Exclude<VoiceSpec, { readonly provider: "prerecorded" }>;

export interface TtsCacheKeyInput {
  readonly voice: SynthesisVoiceSpec;
  readonly normalizedSpokenText: string;
  readonly previousText?: string;
  readonly nextText?: string;
  readonly trim?: boolean;
}

export interface TtsCacheMetadata {
  readonly schemaVersion: 1;
  readonly hash: string;
  readonly provider: Exclude<VoiceSpec["provider"], "prerecorded">;
  readonly model: string;
  readonly voiceId: string;
  readonly durationSec: number;
  readonly rawDurationSec: number;
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frameCount: number;
  readonly rmsDb: number;
  readonly appliedGainDb: number;
  readonly trimmedLeadSec: number;
  readonly trimmedTrailSec: number;
}

export interface CachedBeatAudio {
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly source: "cache" | "synthesized" | "prerecorded";
  readonly hash?: string;
  readonly wavPath: string;
  readonly wavBytes: Uint8Array;
  readonly durationSec: number;
  readonly rawDurationSec: number;
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frameCount: number;
  readonly rmsDb: number;
  readonly appliedGainDb: number;
}

export interface TtsProgressEvent {
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly completed: number;
  readonly total: number;
  readonly status: "cache-hit" | "synthesizing" | "synthesized" | "prerecorded";
  readonly durationSec?: number;
  readonly hash?: string;
}

export interface ResolveStoryboardAudioOptions {
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline?: boolean;
  readonly concurrency?: number;
  readonly trim?: boolean;
  readonly trimPrerecorded?: boolean;
  readonly synthesizer?: TtsSynthesizer;
  readonly ttsOptions?: TtsSynthesizeOptions;
  readonly onProgress?: (event: TtsProgressEvent) => void;
  readonly signal?: AbortSignal;
}

export interface ResolvedStoryboardAudio {
  readonly clips: ReadonlyMap<string, CachedBeatAudio>;
  readonly beatDurations: ReadonlyMap<string, number>;
  readonly cacheDir: string;
  readonly stats: {
    readonly totalBeats: number;
    readonly audioBeats: number;
    readonly silentBeats: number;
    readonly cacheHits: number;
    readonly synthesized: number;
    readonly prerecorded: number;
  };
}

const CACHE_KEY_INPUT_KEYS = keysOf<TtsCacheKeyInput>({
  voice: true,
  normalizedSpokenText: true,
  previousText: true,
  nextText: true,
  trim: true,
});

const RESOLVE_OPTIONS_KEYS = keysOf<ResolveStoryboardAudioOptions>({
  baseDir: true,
  cacheDir: true,
  offline: true,
  concurrency: true,
  trim: true,
  trimPrerecorded: true,
  synthesizer: true,
  ttsOptions: true,
  onProgress: true,
  signal: true,
});

const CACHE_METADATA_KEYS = keysOf<TtsCacheMetadata>({
  schemaVersion: true,
  hash: true,
  provider: true,
  model: true,
  voiceId: true,
  durationSec: true,
  rawDurationSec: true,
  sampleRate: true,
  channels: true,
  frameCount: true,
  rmsDb: true,
  appliedGainDb: true,
  trimmedLeadSec: true,
  trimmedTrailSec: true,
});

function sha256Hex(payload: string): string {
  return createHash("sha256").update(payload, "utf8").digest("hex");
}

function resolveProviderModel(voice: SynthesisVoiceSpec): string {
  switch (voice.provider) {
    case "gemini":
      return voice.model ?? DEFAULT_GEMINI_TTS_MODEL;
    case "elevenlabs":
      return voice.model ?? DEFAULT_ELEVENLABS_TTS_MODEL;
    case "openai":
      return voice.model ?? DEFAULT_OPENAI_TTS_MODEL;
    default: {
      const unreachable: never = voice;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected synthesis voice provider: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}

function normalizeTrimInput(rawTrim: unknown): boolean {
  if (rawTrim === undefined || rawTrim === true) {
    return true;
  }
  if (rawTrim === false) {
    return false;
  }
  throw new F10Error(
    "INVALID_VALUE",
    `trim option must be a boolean (got ${formatUnknownValue(rawTrim)})`,
  );
}

/**
 * Computes the deterministic 64-character lowercase SHA-256 content hash key for a synthesized
 * beat, folding resolved provider defaults, normalized speech, ElevenLabs scene-local continuity
 * context, and canonical trim profile while excluding secrets/API keys.
 */
export function computeTtsCacheKey(input: TtsCacheKeyInput): string {
  if (!isPlainRecord(input)) {
    throw new F10Error("INVALID_VALUE", "computeTtsCacheKey input must be a plain object");
  }
  assertAllowedKeys(input, CACHE_KEY_INPUT_KEYS, "TtsCacheKeyInput");

  const voice = normalizeVoiceSpec(getOwnProperty(input, "voice"), "input.voice");
  if (voice.provider === "prerecorded") {
    throw new F10Error(
      "INVALID_VALUE",
      'computeTtsCacheKey does not accept provider "prerecorded"',
    );
  }

  const rawText = getOwnProperty(input, "normalizedSpokenText");
  if (typeof rawText !== "string" || rawText.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      "computeTtsCacheKey normalizedSpokenText must be a non-empty string",
    );
  }

  const rawPrev = getOwnProperty(input, "previousText");
  if (rawPrev !== undefined && typeof rawPrev !== "string") {
    throw new F10Error("INVALID_VALUE", "computeTtsCacheKey previousText must be a string");
  }
  const rawNext = getOwnProperty(input, "nextText");
  if (rawNext !== undefined && typeof rawNext !== "string") {
    throw new F10Error("INVALID_VALUE", "computeTtsCacheKey nextText must be a string");
  }

  const trimEnabled = normalizeTrimInput(getOwnProperty(input, "trim"));
  const model = resolveProviderModel(voice);
  const speed = normalizeZero(voice.speed ?? DEFAULT_VOICE_SPEED);

  let stylePrompt: string | null = null;
  let languageCode: string | null = null;
  let baseUrl: string | null = null;
  let contextHash: string | null = null;

  switch (voice.provider) {
    case "gemini":
      stylePrompt = voice.style ?? null;
      languageCode = voice.languageCode ?? null;
      break;
    case "elevenlabs":
      if (voice.continuity === true) {
        contextHash = sha256Hex(
          JSON.stringify({
            previousText: rawPrev ?? null,
            nextText: rawNext ?? null,
          }),
        );
      }
      break;
    case "openai":
      stylePrompt = voice.instructions ?? null;
      baseUrl = normalizeHttpBaseUrl(
        voice.baseUrl ?? DEFAULT_OPENAI_BASE_URL,
        "voice.baseUrl",
      ).normalized;
      break;
    default: {
      const unreachable: never = voice;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected synthesis voice provider: ${formatUnknownValue(unreachable)}`,
      );
    }
  }

  const canonicalPayload = {
    schemaVersion: TTS_CACHE_SCHEMA_VERSION,
    provider: voice.provider,
    voiceId: voice.voiceId,
    model,
    speed,
    stylePrompt,
    languageCode,
    baseUrl,
    normalizedSpokenText: rawText,
    contextHash,
    trimProfile: trimEnabled ? DEFAULT_TRIM_OPTIONS : null,
  };

  return sha256Hex(JSON.stringify(canonicalPayload));
}

interface CacheEntryData {
  readonly wavPath: string;
  readonly wavBytes: Uint8Array;
  readonly metadata: TtsCacheMetadata;
}

function isFiniteNonNeg(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function parseCacheMetadata(
  rawJson: string,
  expected: {
    readonly hash: string;
    readonly provider: SynthesisVoiceSpec["provider"];
    readonly model: string;
    readonly voiceId: string;
    readonly beatKey: string;
  },
): TtsCacheMetadata {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch (err: unknown) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `corrupt TTS cache metadata JSON for ${expected.hash}: ${describeError(err)}`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
        cause: err,
      },
    );
  }
  if (!isPlainRecord(parsed)) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `corrupt TTS cache metadata for ${expected.hash}: expected JSON object`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
      },
    );
  }

  for (const key of Object.keys(parsed)) {
    if (!CACHE_METADATA_KEYS.has(key)) {
      throw new VideoError(
        "TTS_CACHE_CORRUPT",
        `corrupt TTS cache metadata for ${expected.hash}: unexpected key "${key}"`,
        {
          provider: expected.provider,
          beatKey: expected.beatKey,
          cacheHash: expected.hash,
        },
      );
    }
  }

  const schemaVersion = getOwnProperty(parsed, "schemaVersion");
  const hash = getOwnProperty(parsed, "hash");
  const provider = getOwnProperty(parsed, "provider");
  const model = getOwnProperty(parsed, "model");
  const voiceId = getOwnProperty(parsed, "voiceId");
  const durationSec = getOwnProperty(parsed, "durationSec");
  const rawDurationSec = getOwnProperty(parsed, "rawDurationSec");
  const sampleRate = getOwnProperty(parsed, "sampleRate");
  const channels = getOwnProperty(parsed, "channels");
  const frameCount = getOwnProperty(parsed, "frameCount");
  const rmsDb = getOwnProperty(parsed, "rmsDb");
  const appliedGainDb = getOwnProperty(parsed, "appliedGainDb");
  const trimmedLeadSec = getOwnProperty(parsed, "trimmedLeadSec");
  const trimmedTrailSec = getOwnProperty(parsed, "trimmedTrailSec");

  if (
    schemaVersion !== TTS_CACHE_SCHEMA_VERSION ||
    hash !== expected.hash ||
    provider !== expected.provider ||
    model !== expected.model ||
    voiceId !== expected.voiceId ||
    !isFiniteNonNeg(durationSec) ||
    !isFiniteNonNeg(rawDurationSec) ||
    typeof sampleRate !== "number" ||
    !Number.isSafeInteger(sampleRate) ||
    sampleRate < 8_000 ||
    sampleRate > 192_000 ||
    (channels !== 1 && channels !== 2) ||
    typeof frameCount !== "number" ||
    !Number.isSafeInteger(frameCount) ||
    frameCount < 0 ||
    !isFiniteNumber(rmsDb) ||
    !isFiniteNumber(appliedGainDb) ||
    !isFiniteNonNeg(trimmedLeadSec) ||
    !isFiniteNonNeg(trimmedTrailSec)
  ) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `corrupt TTS cache metadata for ${expected.hash}: schema or value mismatch`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
      },
    );
  }

  return {
    schemaVersion: 1,
    hash: expected.hash,
    provider: expected.provider,
    model: expected.model,
    voiceId: expected.voiceId,
    durationSec,
    rawDurationSec,
    sampleRate,
    channels,
    frameCount,
    rmsDb,
    appliedGainDb,
    trimmedLeadSec,
    trimmedTrailSec,
  };
}

interface ExpectedCacheEntry {
  readonly hash: string;
  readonly provider: SynthesisVoiceSpec["provider"];
  readonly model: string;
  readonly voiceId: string;
  readonly beatKey: string;
}

function assertAudioNotAborted(signal: AbortSignal | undefined): void {
  if (signal?.aborted === true) {
    throw new VideoError("TTS_REQUEST_FAILED", "TTS audio resolution aborted by caller", {
      cause: signal.reason,
    });
  }
}

async function readValidatedCacheEntry(
  cacheDir: string,
  expected: ExpectedCacheEntry,
): Promise<CacheEntryData | undefined> {
  const wavPath = join(cacheDir, `${expected.hash}.wav`);

  let wavBuf: Buffer;
  try {
    wavBuf = await readFile(wavPath);
  } catch (err: unknown) {
    if (getErrnoCode(err) === "ENOENT") {
      return undefined;
    }
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `unreadable TTS cache WAV "${wavPath}": ${describeError(err)}`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
        cause: err,
      },
    );
  }

  const wavBytes = new Uint8Array(wavBuf.buffer, wavBuf.byteOffset, wavBuf.byteLength);

  let parsed: ReturnType<typeof parseWavHeaderWithChunk>;
  try {
    parsed = parseWavHeaderWithChunk(wavBytes, TTS_CACHE_METADATA_CHUNK_ID, {
      allowStreamingSentinel: false,
    });
  } catch (err: unknown) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `invalid cached WAV "${wavPath}": ${describeError(err)}`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
        cause: err,
      },
    );
  }

  if (parsed.chunk === undefined) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `cached WAV "${wavPath}" is missing required "${TTS_CACHE_METADATA_CHUNK_ID}" metadata chunk`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
      },
    );
  }

  let rawJson: string;
  try {
    rawJson = UTF8_STRICT_DECODER.decode(parsed.chunk);
  } catch (err: unknown) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `corrupt UTF-8 in TTS cache metadata chunk for ${expected.hash}: ${describeError(err)}`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
        cause: err,
      },
    );
  }

  const metadata = parseCacheMetadata(rawJson, expected);
  const { header } = parsed;

  if (
    header.audioFormat !== "pcm" ||
    header.bitsPerSample !== 16 ||
    header.sampleRate !== metadata.sampleRate ||
    header.channels !== metadata.channels ||
    header.frameCount !== metadata.frameCount ||
    Math.abs(header.durationSec - metadata.durationSec) > 1e-6
  ) {
    throw new VideoError(
      "TTS_CACHE_CORRUPT",
      `cached WAV "${wavPath}" metadata disagrees with WAV header`,
      {
        provider: expected.provider,
        beatKey: expected.beatKey,
        cacheHash: expected.hash,
      },
    );
  }

  return { wavPath, wavBytes, metadata };
}

/**
 * Commits a self-describing single-file `.wav` (PCM16 + embedded `f10m` metadata chunk)
 * atomically with zero lockfiles: uses hardlink `link(tmp, wavPath)` for lock-free write-once
 * adoption on concurrent races, falling back to atomic single-file `rename()` on filesystems
 * without hardlink support.
 */
async function commitCacheEntryOnce(
  cacheDir: string,
  expected: ExpectedCacheEntry,
  wavBytes: Uint8Array,
  metadata: TtsCacheMetadata,
  signal: AbortSignal | undefined,
): Promise<CacheEntryData> {
  assertAudioNotAborted(signal);
  const metaPayload = Buffer.from(JSON.stringify(metadata), "utf8");
  const embeddedWav = appendWavChunk(wavBytes, TTS_CACHE_METADATA_CHUNK_ID, metaPayload);

  await mkdir(cacheDir, { recursive: true });
  const wavPath = join(cacheDir, `${expected.hash}.wav`);
  const wavTmp = `${wavPath}.tmp-${process.pid}-${randomUUID()}`;

  try {
    await writeFile(wavTmp, embeddedWav);
    assertAudioNotAborted(signal);

    try {
      await link(wavTmp, wavPath);
      return { wavPath, wavBytes: embeddedWav, metadata };
    } catch (err: unknown) {
      const code = getErrnoCode(err);
      if (code === "EEXIST") {
        const existing = await readValidatedCacheEntry(cacheDir, expected);
        if (existing !== undefined) {
          return existing;
        }
        await rename(wavTmp, wavPath);
        return { wavPath, wavBytes: embeddedWav, metadata };
      }
      if (code !== undefined && HARDLINK_FALLBACK_ERRNO_CODES.has(code)) {
        await rename(wavTmp, wavPath);
        return { wavPath, wavBytes: embeddedWav, metadata };
      }
      throw err;
    }
  } finally {
    await rm(wavTmp, { force: true }).catch(() => undefined);
  }
}

interface TtsBeatTask {
  readonly kind: "tts";
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly voice: SynthesisVoiceSpec;
  readonly model: string;
  readonly spokenText: string;
  readonly previousText?: string;
  readonly nextText?: string;
  readonly hash: string;
}

interface PrerecordedBeatTask {
  readonly kind: "prerecorded";
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly provider: VoiceSpec["provider"];
  readonly resolvedPath: string;
}

type AudioBeatTask = TtsBeatTask | PrerecordedBeatTask;

function isSynthesizer(value: unknown): value is TtsSynthesizer {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const fn: unknown = Reflect.get(value, "synthesize");
  return typeof fn === "function";
}

function isProgressCallback(value: unknown): value is (event: TtsProgressEvent) => void {
  return typeof value === "function";
}

/**
 * Validated fields shared between `resolveStoryboardAudio`, `checkVideo`, and `renderVideo` so
 * all audio options are checked upfront regardless of `estimate`.
 *
 * @internal
 */
export interface ValidatedResolveAudioOptionFields {
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline?: boolean;
  readonly concurrency?: number;
  readonly hasTrim: boolean;
  readonly trimEnabled: boolean;
  readonly trimPrerecorded?: boolean;
  readonly synthesizer?: TtsSynthesizer;
  readonly hasTtsOptions: boolean;
  readonly ttsOptions: TtsSynthesizeOptions;
  readonly onProgress?: (event: TtsProgressEvent) => void;
  readonly signal?: AbortSignal;
}

/**
 * Validates the shared `ResolveStoryboardAudioOptions` fields on a plain options record (after the
 * caller has already validated top-level allowed keys via `assertPlainOptions`).
 *
 * @internal
 */
export function validateResolveAudioOptionFields(
  record: object | undefined,
  context: string,
): ValidatedResolveAudioOptionFields {
  const rawBaseDir = record !== undefined ? getOwnProperty(record, "baseDir") : undefined;
  const baseDir = assertOptionalBaseDir(rawBaseDir);

  const rawCacheDir = record !== undefined ? getOwnProperty(record, "cacheDir") : undefined;
  if (
    rawCacheDir !== undefined &&
    (typeof rawCacheDir !== "string" || rawCacheDir.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} cacheDir must be a non-empty string when provided`,
    );
  }

  const rawOffline = record !== undefined ? getOwnProperty(record, "offline") : undefined;
  if (rawOffline !== undefined && typeof rawOffline !== "boolean") {
    throw new F10Error("INVALID_VALUE", `${context} offline option must be a boolean`);
  }

  const rawConcurrency = record !== undefined ? getOwnProperty(record, "concurrency") : undefined;
  if (
    rawConcurrency !== undefined &&
    (typeof rawConcurrency !== "number" ||
      !Number.isSafeInteger(rawConcurrency) ||
      rawConcurrency < 1)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} concurrency must be an integer >= 1 (got ${formatUnknownValue(rawConcurrency)})`,
    );
  }

  const rawTrim = record !== undefined ? getOwnProperty(record, "trim") : undefined;
  const trimEnabled = normalizeTrimInput(rawTrim);

  const rawTrimPrerecorded =
    record !== undefined ? getOwnProperty(record, "trimPrerecorded") : undefined;
  if (rawTrimPrerecorded !== undefined && typeof rawTrimPrerecorded !== "boolean") {
    throw new F10Error("INVALID_VALUE", `${context} trimPrerecorded option must be a boolean`);
  }

  const rawSynthesizer = record !== undefined ? getOwnProperty(record, "synthesizer") : undefined;
  if (rawSynthesizer !== undefined && !isSynthesizer(rawSynthesizer)) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} synthesizer must provide a synthesize() method`,
    );
  }

  const rawTtsOptions = record !== undefined ? getOwnProperty(record, "ttsOptions") : undefined;
  const validatedTtsOptions = validateTtsOptions(rawTtsOptions, `${context} ttsOptions`);

  const rawOnProgress = record !== undefined ? getOwnProperty(record, "onProgress") : undefined;
  if (rawOnProgress !== undefined && !isProgressCallback(rawOnProgress)) {
    throw new F10Error("INVALID_VALUE", `${context} onProgress must be a function`);
  }

  const rawSignal = record !== undefined ? getOwnProperty(record, "signal") : undefined;
  if (rawSignal !== undefined && !(rawSignal instanceof AbortSignal)) {
    throw new F10Error("INVALID_VALUE", `${context} signal must be an AbortSignal`);
  }

  return {
    ...(baseDir !== undefined ? { baseDir } : {}),
    ...(rawCacheDir !== undefined ? { cacheDir: rawCacheDir } : {}),
    ...(rawOffline !== undefined ? { offline: rawOffline } : {}),
    ...(rawConcurrency !== undefined ? { concurrency: rawConcurrency } : {}),
    hasTrim: rawTrim !== undefined,
    trimEnabled,
    ...(rawTrimPrerecorded !== undefined ? { trimPrerecorded: rawTrimPrerecorded } : {}),
    ...(rawSynthesizer !== undefined ? { synthesizer: rawSynthesizer } : {}),
    hasTtsOptions: rawTtsOptions !== undefined,
    ttsOptions: validatedTtsOptions,
    ...(rawOnProgress !== undefined ? { onProgress: rawOnProgress } : {}),
    ...(rawSignal !== undefined ? { signal: rawSignal } : {}),
  };
}

function resolveDefaultTtsConcurrency(voice: VoiceSpec | undefined): number {
  return voice?.provider === "gemini" ? DEFAULT_GEMINI_TTS_CONCURRENCY : DEFAULT_TTS_CONCURRENCY;
}

interface TtsHashGroup {
  readonly owner: TtsBeatTask;
  readonly followers: TtsBeatTask[];
}

interface PlannedAudioWork {
  readonly tasks: readonly AudioBeatTask[];
  readonly ttsGroupsByHash: ReadonlyMap<string, TtsHashGroup>;
  readonly totalBeats: number;
  readonly silentBeats: number;
  readonly totalAudioBeats: number;
}

interface ResolutionAccumulator {
  readonly clipByBeatKey: Map<string, CachedBeatAudio>;
  readonly totalAudioBeats: number;
  readonly onProgress?: (event: TtsProgressEvent) => void;
  completed: number;
  cacheHits: number;
  synthesized: number;
  prerecorded: number;
}

function toCachedBeatAudio(
  task: TtsBeatTask,
  source: "cache" | "synthesized",
  entry: CacheEntryData,
): CachedBeatAudio {
  return {
    beatKey: task.beatKey,
    sceneIndex: task.sceneIndex,
    beatIndex: task.beatIndex,
    source,
    hash: task.hash,
    wavPath: entry.wavPath,
    wavBytes: entry.wavBytes,
    durationSec: entry.metadata.durationSec,
    rawDurationSec: entry.metadata.rawDurationSec,
    sampleRate: entry.metadata.sampleRate,
    channels: entry.metadata.channels,
    frameCount: entry.metadata.frameCount,
    rmsDb: entry.metadata.rmsDb,
    appliedGainDb: entry.metadata.appliedGainDb,
  };
}

function planAudioTasks(
  normalized: StoryboardSpec,
  effectiveBaseDir: string,
  hasTrim: boolean,
  trimEnabled: boolean,
): PlannedAudioWork {
  const seenBeatKeys = new Set<string>();
  const tasks: AudioBeatTask[] = [];
  let totalBeats = 0;
  let silentBeats = 0;

  for (let s = 0; s < normalized.scenes.length; s += 1) {
    const currentScene = normalized.scenes[s];
    if (currentScene === undefined) {
      continue;
    }

    const speeches = currentScene.beats.map((b) => resolveBeatSpeech(b, normalized.pronunciations));

    for (let b = 0; b < currentScene.beats.length; b += 1) {
      const currentBeat = currentScene.beats[b];
      const speech = speeches[b];
      if (currentBeat === undefined || speech === undefined) {
        continue;
      }
      totalBeats += 1;

      const key = beatKey(s, b, currentBeat.id);
      if (seenBeatKeys.has(key)) {
        throw new F10Error(
          "INVALID_VALUE",
          `duplicate computed beatKey "${key}" at scenes[${s}].beats[${b}]`,
          { astPath: `scenes[${s}].beats[${b}]` },
        );
      }
      seenBeatKeys.add(key);

      if (currentBeat.audioFile !== undefined) {
        const resolvedPath = resolvePrerecordedAudioPath({
          baseDir: effectiveBaseDir,
          audioFile: currentBeat.audioFile,
        });
        tasks.push({
          kind: "prerecorded",
          beatKey: key,
          sceneIndex: s,
          beatIndex: b,
          provider: normalized.voice?.provider ?? "prerecorded",
          resolvedPath,
        });
        continue;
      }

      const voice = normalized.voice;
      if (voice === undefined) {
        silentBeats += 1;
        continue;
      }

      if (voice.provider === "prerecorded") {
        if (speech.spokenText === undefined) {
          silentBeats += 1;
          continue;
        }
        const resolvedPath = resolvePrerecordedAudioPath({
          baseDir: effectiveBaseDir,
          ...(voice.baseDir !== undefined ? { voiceBaseDir: voice.baseDir } : {}),
          beatKey: key,
        });
        tasks.push({
          kind: "prerecorded",
          beatKey: key,
          sceneIndex: s,
          beatIndex: b,
          provider: "prerecorded",
          resolvedPath,
        });
        continue;
      }

      if (speech.spokenText === undefined) {
        silentBeats += 1;
        continue;
      }

      let previousText: string | undefined;
      let nextText: string | undefined;
      if (voice.provider === "elevenlabs" && voice.continuity === true) {
        for (let p = b - 1; p >= 0; p -= 1) {
          const prevSpoken = speeches[p]?.spokenText;
          if (prevSpoken !== undefined) {
            previousText = prevSpoken;
            break;
          }
        }
        for (let n = b + 1; n < speeches.length; n += 1) {
          const nextSpoken = speeches[n]?.spokenText;
          if (nextSpoken !== undefined) {
            nextText = nextSpoken;
            break;
          }
        }
      }

      const hash = computeTtsCacheKey({
        voice,
        normalizedSpokenText: speech.spokenText,
        ...(previousText !== undefined ? { previousText } : {}),
        ...(nextText !== undefined ? { nextText } : {}),
        ...(hasTrim ? { trim: trimEnabled } : {}),
      });

      tasks.push({
        kind: "tts",
        beatKey: key,
        sceneIndex: s,
        beatIndex: b,
        voice,
        model: resolveProviderModel(voice),
        spokenText: speech.spokenText,
        ...(previousText !== undefined ? { previousText } : {}),
        ...(nextText !== undefined ? { nextText } : {}),
        hash,
      });
    }
  }

  const ttsGroupsByHash = new Map<string, TtsHashGroup>();
  for (const task of tasks) {
    if (task.kind !== "tts") {
      continue;
    }
    const existing = ttsGroupsByHash.get(task.hash);
    if (existing === undefined) {
      ttsGroupsByHash.set(task.hash, { owner: task, followers: [] });
    } else {
      existing.followers.push(task);
    }
  }

  return {
    tasks,
    ttsGroupsByHash,
    totalBeats,
    silentBeats,
    totalAudioBeats: tasks.length,
  };
}

async function inspectDiskCache(
  ttsGroupsByHash: ReadonlyMap<string, TtsHashGroup>,
  effectiveCacheDir: string,
  offline: boolean,
  signal: AbortSignal | undefined,
): Promise<{
  readonly warmByHash: ReadonlyMap<string, CacheEntryData>;
  readonly coldGroups: readonly TtsHashGroup[];
}> {
  assertAudioNotAborted(signal);
  const warmByHash = new Map<string, CacheEntryData>();
  const coldGroups: TtsHashGroup[] = [];

  for (const [hash, group] of ttsGroupsByHash) {
    assertAudioNotAborted(signal);
    const cached = await readValidatedCacheEntry(effectiveCacheDir, {
      hash,
      provider: group.owner.voice.provider,
      model: group.owner.model,
      voiceId: group.owner.voice.voiceId,
      beatKey: group.owner.beatKey,
    });
    if (cached !== undefined) {
      warmByHash.set(hash, cached);
    } else {
      coldGroups.push(group);
    }
  }

  assertAudioNotAborted(signal);

  if (offline && coldGroups.length > 0) {
    const firstMiss = coldGroups[0];
    if (firstMiss !== undefined) {
      throw new VideoError(
        "TTS_CACHE_MISS",
        `offline mode: missing cached TTS audio for beat "${firstMiss.owner.beatKey}" (hash ${firstMiss.owner.hash})`,
        {
          provider: firstMiss.owner.voice.provider,
          beatKey: firstMiss.owner.beatKey,
          cacheHash: firstMiss.owner.hash,
        },
      );
    }
  }

  return { warmByHash, coldGroups };
}

async function loadPrerecordedClip(
  task: PrerecordedBeatTask,
  trimPrerecorded: boolean,
): Promise<CachedBeatAudio> {
  let rawBuf: Buffer;
  try {
    rawBuf = await readFile(task.resolvedPath);
  } catch (err: unknown) {
    throw new VideoError(
      "AUDIO_FILE_NOT_FOUND",
      `pre-recorded audio file not found or unreadable at "${task.resolvedPath}": ${describeError(err)}`,
      {
        provider: task.provider,
        beatKey: task.beatKey,
        cause: err,
      },
    );
  }

  const rawBytes = new Uint8Array(rawBuf.buffer, rawBuf.byteOffset, rawBuf.byteLength);
  let parsed: ReturnType<typeof parseWav>;
  try {
    parsed = parseWav(rawBytes, { allowStreamingSentinel: false });
  } catch (err: unknown) {
    if (isVideoError(err) && err.code === "INVALID_WAV") {
      throw new VideoError(
        "INVALID_WAV",
        `invalid pre-recorded WAV "${task.resolvedPath}": ${err.message}`,
        { provider: task.provider, beatKey: task.beatKey, cause: err },
      );
    }
    throw err;
  }

  if (trimPrerecorded) {
    const trimmed = trimAndLevelWav(parsed);
    return {
      beatKey: task.beatKey,
      sceneIndex: task.sceneIndex,
      beatIndex: task.beatIndex,
      source: "prerecorded",
      wavPath: task.resolvedPath,
      wavBytes: trimmed.wavBytes,
      durationSec: trimmed.durationSec,
      rawDurationSec: trimmed.rawDurationSec,
      sampleRate: parsed.sampleRate,
      channels: parsed.channels,
      frameCount: trimmed.audio.frameCount,
      rmsDb: trimmed.activeRmsDbfs,
      appliedGainDb: trimmed.appliedGainDb,
    };
  }

  return {
    beatKey: task.beatKey,
    sceneIndex: task.sceneIndex,
    beatIndex: task.beatIndex,
    source: "prerecorded",
    wavPath: task.resolvedPath,
    wavBytes: encodeWavPcm16(parsed.samples, parsed.sampleRate, parsed.channels),
    durationSec: parsed.durationSec,
    rawDurationSec: parsed.durationSec,
    sampleRate: parsed.sampleRate,
    channels: parsed.channels,
    frameCount: parsed.frameCount,
    rmsDb: measureClipRmsDbfs(parsed.samples),
    appliedGainDb: 0,
  };
}

async function loadLocalBeats(
  tasks: readonly AudioBeatTask[],
  warmByHash: ReadonlyMap<string, CacheEntryData>,
  trimPrerecorded: boolean,
  signal: AbortSignal | undefined,
  acc: ResolutionAccumulator,
): Promise<void> {
  for (const task of tasks) {
    assertAudioNotAborted(signal);
    if (task.kind === "prerecorded") {
      const clip = await loadPrerecordedClip(task, trimPrerecorded);
      assertAudioNotAborted(signal);
      acc.clipByBeatKey.set(task.beatKey, clip);
      acc.prerecorded += 1;
      acc.completed += 1;
      acc.onProgress?.({
        beatKey: task.beatKey,
        sceneIndex: task.sceneIndex,
        beatIndex: task.beatIndex,
        completed: acc.completed,
        total: acc.totalAudioBeats,
        status: "prerecorded",
        durationSec: clip.durationSec,
      });
    } else {
      const warm = warmByHash.get(task.hash);
      if (warm !== undefined) {
        acc.clipByBeatKey.set(task.beatKey, toCachedBeatAudio(task, "cache", warm));
        acc.cacheHits += 1;
        acc.completed += 1;
        acc.onProgress?.({
          beatKey: task.beatKey,
          sceneIndex: task.sceneIndex,
          beatIndex: task.beatIndex,
          completed: acc.completed,
          total: acc.totalAudioBeats,
          status: "cache-hit",
          durationSec: warm.metadata.durationSec,
          hash: task.hash,
        });
      }
    }
  }
  assertAudioNotAborted(signal);
}

async function synthesizeColdGroups(params: {
  readonly coldGroups: readonly TtsHashGroup[];
  readonly effectiveBaseDir: string;
  readonly effectiveCacheDir: string;
  readonly concurrency: number;
  readonly trimEnabled: boolean;
  readonly rawSynthesizer: TtsSynthesizer | undefined;
  readonly validatedTtsOptions: TtsSynthesizeOptions;
  readonly combinedSignal: AbortSignal | undefined;
  readonly acc: ResolutionAccumulator;
}): Promise<void> {
  const {
    coldGroups,
    effectiveBaseDir,
    effectiveCacheDir,
    concurrency,
    trimEnabled,
    rawSynthesizer,
    validatedTtsOptions,
    combinedSignal,
    acc,
  } = params;

  assertAudioNotAborted(combinedSignal);
  const synthesizer: TtsSynthesizer =
    rawSynthesizer ?? createDefaultTtsSynthesizer(validatedTtsOptions);

  const poolAbort = new AbortController();
  const onCallerAbort = (): void => {
    poolAbort.abort(combinedSignal?.reason);
  };
  if (combinedSignal !== undefined) {
    if (combinedSignal.aborted) {
      poolAbort.abort(combinedSignal.reason);
    } else {
      combinedSignal.addEventListener("abort", onCallerAbort, { once: true });
    }
  }

  const perCallTtsOptions: TtsSynthesizeOptions = {
    ...validatedTtsOptions,
    baseDir: effectiveBaseDir,
    signal: poolAbort.signal,
  };

  let nextIndex = 0;
  let firstError: unknown;
  let hasFailed = false;

  const runWorker = async (): Promise<void> => {
    while (!hasFailed) {
      const idx = nextIndex;
      if (idx >= coldGroups.length) {
        return;
      }
      nextIndex = idx + 1;
      const group = coldGroups[idx];
      if (group === undefined) {
        return;
      }
      const { owner, followers } = group;

      try {
        assertAudioNotAborted(poolAbort.signal);
        acc.onProgress?.({
          beatKey: owner.beatKey,
          sceneIndex: owner.sceneIndex,
          beatIndex: owner.beatIndex,
          completed: acc.completed,
          total: acc.totalAudioBeats,
          status: "synthesizing",
          hash: owner.hash,
        });

        const rawResult = await synthesizer.synthesize(
          {
            text: owner.spokenText,
            voice: owner.voice,
            beatKey: owner.beatKey,
            ...(owner.previousText !== undefined ? { previousText: owner.previousText } : {}),
            ...(owner.nextText !== undefined ? { nextText: owner.nextText } : {}),
          },
          perCallTtsOptions,
        );
        assertAudioNotAborted(poolAbort.signal);

        const decoded = parseWav(rawResult.wavBytes, { allowStreamingSentinel: false });
        let finalWavBytes: Uint8Array;
        let durationSec: number;
        let rawDurationSec: number;
        let frameCount: number;
        let rmsDb: number;
        let appliedGainDb: number;
        let trimmedLeadSec: number;
        let trimmedTrailSec: number;

        if (trimEnabled) {
          const trimmed = trimAndLevelWav(decoded);
          finalWavBytes = trimmed.wavBytes;
          durationSec = trimmed.durationSec;
          rawDurationSec = trimmed.rawDurationSec;
          frameCount = trimmed.audio.frameCount;
          rmsDb = trimmed.activeRmsDbfs;
          appliedGainDb = trimmed.appliedGainDb;
          trimmedLeadSec = trimmed.trimmedLeadSec;
          trimmedTrailSec = trimmed.trimmedTrailSec;
        } else {
          finalWavBytes = encodeWavPcm16(decoded.samples, decoded.sampleRate, decoded.channels);
          durationSec = decoded.durationSec;
          rawDurationSec = decoded.durationSec;
          frameCount = decoded.frameCount;
          rmsDb = measureClipRmsDbfs(decoded.samples);
          appliedGainDb = 0;
          trimmedLeadSec = 0;
          trimmedTrailSec = 0;
        }

        const metadata: TtsCacheMetadata = {
          schemaVersion: TTS_CACHE_SCHEMA_VERSION,
          hash: owner.hash,
          provider: owner.voice.provider,
          model: owner.model,
          voiceId: owner.voice.voiceId,
          durationSec,
          rawDurationSec,
          sampleRate: decoded.sampleRate,
          channels: decoded.channels,
          frameCount,
          rmsDb,
          appliedGainDb,
          trimmedLeadSec,
          trimmedTrailSec,
        };

        const committed = await commitCacheEntryOnce(
          effectiveCacheDir,
          {
            hash: owner.hash,
            provider: owner.voice.provider,
            model: owner.model,
            voiceId: owner.voice.voiceId,
            beatKey: owner.beatKey,
          },
          finalWavBytes,
          metadata,
          poolAbort.signal,
        );
        assertAudioNotAborted(poolAbort.signal);

        acc.clipByBeatKey.set(owner.beatKey, toCachedBeatAudio(owner, "synthesized", committed));
        acc.synthesized += 1;
        acc.completed += 1;
        acc.onProgress?.({
          beatKey: owner.beatKey,
          sceneIndex: owner.sceneIndex,
          beatIndex: owner.beatIndex,
          completed: acc.completed,
          total: acc.totalAudioBeats,
          status: "synthesized",
          durationSec: committed.metadata.durationSec,
          hash: owner.hash,
        });

        for (const follower of followers) {
          assertAudioNotAborted(poolAbort.signal);
          acc.clipByBeatKey.set(follower.beatKey, toCachedBeatAudio(follower, "cache", committed));
          acc.cacheHits += 1;
          acc.completed += 1;
          acc.onProgress?.({
            beatKey: follower.beatKey,
            sceneIndex: follower.sceneIndex,
            beatIndex: follower.beatIndex,
            completed: acc.completed,
            total: acc.totalAudioBeats,
            status: "cache-hit",
            durationSec: committed.metadata.durationSec,
            hash: follower.hash,
          });
        }
      } catch (err: unknown) {
        if (!hasFailed) {
          hasFailed = true;
          firstError = err;
          poolAbort.abort(err);
        }
        return;
      }
    }
  };

  try {
    const workerCount = Math.min(concurrency, coldGroups.length);
    const workers: Promise<void>[] = [];
    for (let w = 0; w < workerCount; w += 1) {
      workers.push(runWorker());
    }
    await Promise.allSettled(workers);
  } finally {
    combinedSignal?.removeEventListener("abort", onCallerAbort);
  }

  if (hasFailed) {
    throw firstError;
  }
}

async function resolveNormalizedStoryboardAudioWithFields(
  normalized: StoryboardSpec,
  fields: ValidatedResolveAudioOptionFields,
): Promise<ResolvedStoryboardAudio> {
  const offline = fields.offline ?? false;
  const concurrency = fields.concurrency ?? resolveDefaultTtsConcurrency(normalized.voice);
  const trimPrerecorded = fields.trimPrerecorded ?? false;
  const validatedTtsOptions = fields.ttsOptions;

  const combinedSignal =
    fields.signal !== undefined && validatedTtsOptions.signal !== undefined
      ? AbortSignal.any([fields.signal, validatedTtsOptions.signal])
      : (fields.signal ?? validatedTtsOptions.signal);

  const effectiveBaseDir = resolve(fields.baseDir ?? process.cwd());
  const effectiveCacheDir =
    fields.cacheDir !== undefined
      ? resolve(effectiveBaseDir, fields.cacheDir)
      : resolve(effectiveBaseDir, DEFAULT_TTS_CACHE_SUBDIR);

  // Stage 1: Plan beat tasks and group TTS beats by deterministic content hash.
  const plan = planAudioTasks(normalized, effectiveBaseDir, fields.hasTrim, fields.trimEnabled);

  // Stage 2: Inspect single-file `.wav` cache entries on disk (read-only).
  const { warmByHash, coldGroups } = await inspectDiskCache(
    plan.ttsGroupsByHash,
    effectiveCacheDir,
    offline,
    combinedSignal,
  );

  const acc: ResolutionAccumulator = {
    clipByBeatKey: new Map<string, CachedBeatAudio>(),
    totalAudioBeats: plan.totalAudioBeats,
    ...(fields.onProgress !== undefined ? { onProgress: fields.onProgress } : {}),
    completed: 0,
    cacheHits: 0,
    synthesized: 0,
    prerecorded: 0,
  };

  // Stage 3: Load pre-recorded WAVs fresh from disk and emit warm cache hits in storyboard order.
  await loadLocalBeats(plan.tasks, warmByHash, trimPrerecorded, combinedSignal, acc);

  // Stage 4: Bounded-concurrency cold synthesis with atomic lock-free commits.
  if (coldGroups.length > 0) {
    await synthesizeColdGroups({
      coldGroups,
      effectiveBaseDir,
      effectiveCacheDir,
      concurrency,
      trimEnabled: fields.trimEnabled,
      rawSynthesizer: fields.synthesizer,
      validatedTtsOptions,
      combinedSignal,
      acc,
    });
  }

  assertAudioNotAborted(combinedSignal);

  // Materialize clips & beatDurations maps in exact deterministic storyboard order.
  const clips = new Map<string, CachedBeatAudio>();
  const beatDurations = new Map<string, number>();
  for (const task of plan.tasks) {
    const entry = acc.clipByBeatKey.get(task.beatKey);
    if (entry !== undefined) {
      clips.set(task.beatKey, entry);
      beatDurations.set(task.beatKey, entry.durationSec);
    }
  }

  return {
    clips,
    beatDurations,
    cacheDir: effectiveCacheDir,
    stats: {
      totalBeats: plan.totalBeats,
      audioBeats: plan.totalAudioBeats,
      silentBeats: plan.silentBeats,
      cacheHits: acc.cacheHits,
      synthesized: acc.synthesized,
      prerecorded: acc.prerecorded,
    },
  };
}

/**
 * Resolves audio for an already-normalized `StoryboardSpec` (retaining `seenBeatKeys` uniqueness
 * enforcement for `checkVideo({ estimate: false })`).
 *
 * @internal
 */
export async function resolveNormalizedStoryboardAudio(
  normalized: StoryboardSpec,
  options?: ResolveStoryboardAudioOptions,
): Promise<ResolvedStoryboardAudio> {
  const validatedOpts = assertPlainOptions(
    options,
    "resolveStoryboardAudio options",
    RESOLVE_OPTIONS_KEYS,
  );
  const fields = validateResolveAudioOptionFields(validatedOpts, "resolveStoryboardAudio");
  return resolveNormalizedStoryboardAudioWithFields(normalized, fields);
}

/**
 * Resolves, caches, trims/levels, and loads audio for every voiced beat in a `StoryboardSpec`.
 *
 * - Pre-recorded beats (`beat.audioFile` / `provider: "prerecorded"`) read fresh from disk.
 * - Synthesized beats resolve via self-describing single-file `.f10-cache/tts/<sha256>.wav`
 *   entries (PCM16 + embedded `f10m` metadata chunk) with lock-free atomic commits, bounded
 *   cold-fill concurrency, and in-flight deduplication across identical spoken beats.
 * - Under `offline: true`, any uncached TTS beat fails fast with `VideoError("TTS_CACHE_MISS")`.
 */
export async function resolveStoryboardAudio(
  storyboard: StoryboardSpec,
  options?: ResolveStoryboardAudioOptions,
): Promise<ResolvedStoryboardAudio> {
  const validatedOpts = assertPlainOptions(
    options,
    "resolveStoryboardAudio options",
    RESOLVE_OPTIONS_KEYS,
  );
  const fields = validateResolveAudioOptionFields(validatedOpts, "resolveStoryboardAudio");
  const normalized = normalizeStoryboardSpec(storyboard);
  return resolveNormalizedStoryboardAudioWithFields(normalized, fields);
}
