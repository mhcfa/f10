/**
 * Zero-dependency `fetch` TTS provider adapters (Gemini TTS, ElevenLabs, OpenAI / local HTTP)
 * and pre-recorded `.wav` disk resolver with bounded retries, timeouts, and secret redaction.
 */

import { readFile } from "node:fs/promises";
import { isAbsolute, relative, resolve } from "node:path";

import { F10Error, describeError, formatUnknownValue } from "../../errors.js";
import {
  assertAllowedKeys,
  assertOptionalBaseDir,
  assertPlainOptions,
  getOwnProperty,
  isPlainRecord,
  keysOf,
} from "../../validate.js";
import { normalizeVoiceSpec } from "../../video/builders.js";
import { DEFAULT_GEMINI_TTS_MODEL } from "../../video/spec.js";
import type { VoiceSpec } from "../../video/spec.js";
import { VideoError, isSignalAborted, isVideoError } from "./errors.js";
import { encodeWavPcm16, parseWav, wrapPcm16AsWav } from "./wav.js";

const DEFAULT_TTS_TIMEOUT_MS = 120_000;
const DEFAULT_TTS_MAX_RETRIES = 2;
const DEFAULT_TTS_RETRY_BASE_DELAY_MS = 1_500;
export const DEFAULT_ELEVENLABS_TTS_MODEL = "eleven_multilingual_v2";
export const DEFAULT_OPENAI_TTS_MODEL = "gpt-4o-mini-tts";
export const DEFAULT_OPENAI_BASE_URL = "https://api.openai.com/v1";

const DEFAULT_GEMINI_API_BASE_URL = "https://generativelanguage.googleapis.com";
const DEFAULT_ELEVENLABS_API_BASE_URL = "https://api.elevenlabs.io";
const MAX_ERROR_SNIPPET_CHARS = 512;
const STRICT_BASE64_RE = /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/;
const ASCII_WS_RE = /[ \t\r\n]+/g;
const POSITIVE_INT_RE = /^[0-9]+$/;
const GEMINI_RETRY_INFO_TYPE_URL = "type.googleapis.com/google.rpc.RetryInfo";
const GEMINI_WHOLE_SECOND_RETRY_PAD_MS = 1_000;
const PROTOBUF_DURATION_SEC_RE = /^([0-9]+)(?:\.([0-9]+))?s$/;

export type FetchLike = (input: string | URL, init?: RequestInit) => Promise<Response>;

export interface TtsSynthesizeRequest {
  readonly text: string;
  readonly voice: VoiceSpec;
  readonly beatKey?: string;
  readonly audioFile?: string;
  readonly previousText?: string;
  readonly nextText?: string;
}

export interface TtsSynthesizeResult {
  readonly wavBytes: Uint8Array;
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frameCount: number;
  readonly durationSec: number;
}

export interface TtsSynthesizeOptions {
  readonly fetch?: FetchLike;
  readonly apiKey?: string;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly baseDir?: string;
  readonly timeoutMs?: number;
  readonly maxRetries?: number;
  readonly retryBaseDelayMs?: number;
  readonly signal?: AbortSignal;
  readonly apiBaseUrls?: {
    readonly gemini?: string;
    readonly elevenlabs?: string;
  };
}

export interface TtsSynthesizer {
  synthesize(
    request: TtsSynthesizeRequest,
    options?: TtsSynthesizeOptions,
  ): Promise<TtsSynthesizeResult>;
}

const REQUEST_KEYS = keysOf<TtsSynthesizeRequest>({
  text: true,
  voice: true,
  beatKey: true,
  audioFile: true,
  previousText: true,
  nextText: true,
});

const TTS_OPTION_KEYS = keysOf<TtsSynthesizeOptions>({
  fetch: true,
  apiKey: true,
  env: true,
  baseDir: true,
  timeoutMs: true,
  maxRetries: true,
  retryBaseDelayMs: true,
  signal: true,
  apiBaseUrls: true,
});

const API_BASE_URL_KEYS = keysOf<NonNullable<TtsSynthesizeOptions["apiBaseUrls"]>>({
  gemini: true,
  elevenlabs: true,
});

function assertNonEmptyText(value: unknown, label: string): string {
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must be a non-empty string (got ${formatUnknownValue(value)})`,
    );
  }
  return value;
}

function assertOptionalString(value: unknown, label: string): string | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (typeof value !== "string") {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must be a string when provided (got ${formatUnknownValue(value)})`,
    );
  }
  return value;
}

/**
 * Validates and normalizes an `http:` or `https:` base URL, stripping trailing slashes.
 *
 * @internal
 */
export function normalizeHttpBaseUrl(
  rawUrl: string,
  label: string,
): {
  readonly url: URL;
  readonly normalized: string;
} {
  let parsed: URL;
  try {
    parsed = new URL(rawUrl);
  } catch (err: unknown) {
    throw new F10Error("INVALID_VALUE", `${label} must be a valid http(s) URL: "${rawUrl}"`, {
      cause: err,
    });
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must use http: or https: protocol (got "${parsed.protocol}")`,
    );
  }
  if (parsed.username.length > 0 || parsed.password.length > 0) {
    throw new F10Error("INVALID_VALUE", `${label} must not include embedded credentials`);
  }
  if (parsed.search.length > 0 || parsed.hash.length > 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must not include query string or fragment: "${rawUrl}"`,
    );
  }
  const normalized = parsed.href.replace(/\/+$/, "");
  return { url: parsed, normalized };
}

interface ValidatedTtsOptions {
  readonly fetch?: FetchLike;
  readonly apiKey?: string;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly baseDir?: string;
  readonly timeoutMs?: number;
  readonly maxRetries?: number;
  readonly retryBaseDelayMs?: number;
  readonly signal?: AbortSignal;
  readonly apiBaseUrls?: {
    readonly gemini?: string;
    readonly elevenlabs?: string;
  };
}

function isFetchLike(value: unknown): value is FetchLike {
  return typeof value === "function";
}

function isEnvRecord(value: unknown): value is Readonly<Record<string, string | undefined>> {
  if (value !== process.env && !isPlainRecord(value)) {
    return false;
  }
  for (const key of Object.keys(value)) {
    const v: unknown = Reflect.get(value, key);
    if (v !== undefined && typeof v !== "string") {
      return false;
    }
  }
  return true;
}

/**
 * Internal validator for `TtsSynthesizeOptions` (shared by `tts.ts`, `cache.ts`, `check.ts`).
 *
 * @internal
 */
export function validateTtsOptions(options: unknown, context = "TTS options"): ValidatedTtsOptions {
  const validated = assertPlainOptions(options, context, TTS_OPTION_KEYS);
  if (validated === undefined) {
    return {};
  }

  const rawFetch = getOwnProperty(validated, "fetch");
  if (rawFetch !== undefined && !isFetchLike(rawFetch)) {
    throw new F10Error("INVALID_VALUE", `${context}.fetch must be a function`);
  }

  const apiKey = assertOptionalString(getOwnProperty(validated, "apiKey"), `${context}.apiKey`);

  const rawEnv = getOwnProperty(validated, "env");
  if (rawEnv !== undefined && !isEnvRecord(rawEnv)) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context}.env must be a plain record of string | undefined values`,
    );
  }

  const baseDir = assertOptionalBaseDir(getOwnProperty(validated, "baseDir"));

  const rawTimeoutMs = getOwnProperty(validated, "timeoutMs");
  if (
    rawTimeoutMs !== undefined &&
    (typeof rawTimeoutMs !== "number" || !Number.isFinite(rawTimeoutMs) || rawTimeoutMs <= 0)
  ) {
    throw new F10Error("INVALID_VALUE", `${context}.timeoutMs must be a finite number > 0`);
  }

  const rawMaxRetries = getOwnProperty(validated, "maxRetries");
  if (
    rawMaxRetries !== undefined &&
    (typeof rawMaxRetries !== "number" || !Number.isSafeInteger(rawMaxRetries) || rawMaxRetries < 0)
  ) {
    throw new F10Error("INVALID_VALUE", `${context}.maxRetries must be a non-negative integer`);
  }

  const rawRetryBaseDelayMs = getOwnProperty(validated, "retryBaseDelayMs");
  if (
    rawRetryBaseDelayMs !== undefined &&
    (typeof rawRetryBaseDelayMs !== "number" ||
      !Number.isFinite(rawRetryBaseDelayMs) ||
      rawRetryBaseDelayMs < 0)
  ) {
    throw new F10Error("INVALID_VALUE", `${context}.retryBaseDelayMs must be a finite number >= 0`);
  }

  const rawSignal = getOwnProperty(validated, "signal");
  if (rawSignal !== undefined && !(rawSignal instanceof AbortSignal)) {
    throw new F10Error("INVALID_VALUE", `${context}.signal must be an AbortSignal`);
  }

  const rawApiBaseUrls = getOwnProperty(validated, "apiBaseUrls");
  let apiBaseUrls: { readonly gemini?: string; readonly elevenlabs?: string } | undefined;
  if (rawApiBaseUrls !== undefined) {
    const validatedUrls = assertPlainOptions(
      rawApiBaseUrls,
      `${context}.apiBaseUrls`,
      API_BASE_URL_KEYS,
    );
    if (validatedUrls !== undefined) {
      const rawGemini = getOwnProperty(validatedUrls, "gemini");
      const rawEleven = getOwnProperty(validatedUrls, "elevenlabs");
      const gemini =
        rawGemini !== undefined
          ? normalizeHttpBaseUrl(
              assertNonEmptyText(rawGemini, `${context}.apiBaseUrls.gemini`),
              `${context}.apiBaseUrls.gemini`,
            ).normalized
          : undefined;
      const elevenlabs =
        rawEleven !== undefined
          ? normalizeHttpBaseUrl(
              assertNonEmptyText(rawEleven, `${context}.apiBaseUrls.elevenlabs`),
              `${context}.apiBaseUrls.elevenlabs`,
            ).normalized
          : undefined;
      apiBaseUrls = {
        ...(gemini !== undefined ? { gemini } : {}),
        ...(elevenlabs !== undefined ? { elevenlabs } : {}),
      };
    }
  }

  return {
    ...(rawFetch !== undefined ? { fetch: rawFetch } : {}),
    ...(apiKey !== undefined ? { apiKey } : {}),
    ...(rawEnv !== undefined ? { env: rawEnv } : {}),
    ...(baseDir !== undefined ? { baseDir } : {}),
    ...(rawTimeoutMs !== undefined ? { timeoutMs: rawTimeoutMs } : {}),
    ...(rawMaxRetries !== undefined ? { maxRetries: rawMaxRetries } : {}),
    ...(rawRetryBaseDelayMs !== undefined ? { retryBaseDelayMs: rawRetryBaseDelayMs } : {}),
    ...(rawSignal !== undefined ? { signal: rawSignal } : {}),
    ...(apiBaseUrls !== undefined ? { apiBaseUrls } : {}),
  };
}

/**
 * Resolves a pre-recorded `.wav` file path with strict path-traversal protection for `beatKey`.
 *
 * @internal
 */
export function resolvePrerecordedAudioPath(params: {
  readonly baseDir: string;
  readonly audioFile?: string;
  readonly voiceBaseDir?: string;
  readonly beatKey?: string;
}): string {
  if (params.audioFile !== undefined) {
    const file = assertNonEmptyText(params.audioFile, "beat.audioFile");
    return resolve(params.baseDir, file);
  }
  const key = params.beatKey;
  if (typeof key !== "string" || key.length === 0) {
    throw new F10Error("INVALID_VALUE", "prerecorded synthesis requires a non-empty beatKey");
  }
  if (
    key.includes("/") ||
    key.includes("\\") ||
    key.includes("\0") ||
    key === "." ||
    key === ".."
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid beatKey "${key}" for prerecorded audio: path separators and traversal segments are forbidden`,
    );
  }
  const audioRoot = resolve(params.baseDir, params.voiceBaseDir ?? ".");
  const resolvedPath = resolve(audioRoot, `${key}.wav`);
  const rel = relative(audioRoot, resolvedPath);
  if (
    rel.length === 0 ||
    rel === ".." ||
    rel.startsWith("../") ||
    rel.startsWith("..\\") ||
    isAbsolute(rel) ||
    rel.includes("/") ||
    rel.includes("\\")
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `beatKey "${key}" escapes prerecorded audio root "${audioRoot}"`,
    );
  }
  return resolvedPath;
}

function redactSecret(text: string, secret: string | undefined): string {
  if (secret === undefined || secret.length === 0) {
    return text;
  }
  let scrubbed = text.replaceAll(secret, "[REDACTED]");
  const encoded = encodeURIComponent(secret);
  if (encoded.length > 0 && encoded !== secret) {
    scrubbed = scrubbed.replaceAll(encoded, "[REDACTED]");
  }
  return scrubbed;
}

function normalizeNonEmptySecret(raw: string | undefined): string | undefined {
  if (raw === undefined) {
    return undefined;
  }
  const trimmed = raw.trim();
  return trimmed.length > 0 ? trimmed : undefined;
}

function isLoopbackHost(hostname: string): boolean {
  const lower = hostname.toLowerCase();
  return lower === "localhost" || lower === "127.0.0.1" || lower === "::1" || lower === "[::1]";
}

function startsWithRiff(bytes: Uint8Array): boolean {
  return (
    bytes.byteLength >= 4 &&
    bytes[0] === 0x52 &&
    bytes[1] === 0x49 &&
    bytes[2] === 0x46 &&
    bytes[3] === 0x46
  );
}

function parseMediaType(contentTypeHeader: string | null): string {
  if (contentTypeHeader === null) {
    return "";
  }
  const semi = contentTypeHeader.indexOf(";");
  const main = semi >= 0 ? contentTypeHeader.slice(0, semi) : contentTypeHeader;
  return main.trim().toLowerCase();
}

function isTextOrJsonContentType(contentTypeHeader: string | null): boolean {
  const mediaType = parseMediaType(contentTypeHeader);
  return (
    mediaType.startsWith("text/") ||
    mediaType === "application/json" ||
    mediaType === "application/problem+json"
  );
}

function canonicalizeHttpWav(
  bytes: Uint8Array,
  provider: VoiceSpec["provider"],
  beatKey: string | undefined,
): TtsSynthesizeResult {
  try {
    const parsed = parseWav(bytes, { allowStreamingSentinel: true });
    if (parsed.frameCount === 0) {
      throw new VideoError("TTS_INVALID_RESPONSE", `${provider} TTS returned 0 audio frames`, {
        provider,
        ...(beatKey !== undefined ? { beatKey } : {}),
      });
    }
    const wavBytes = encodeWavPcm16(parsed.samples, parsed.sampleRate, parsed.channels);
    return {
      wavBytes,
      sampleRate: parsed.sampleRate,
      channels: parsed.channels,
      frameCount: parsed.frameCount,
      durationSec: parsed.durationSec,
    };
  } catch (err: unknown) {
    if (isVideoError(err) && err.code === "TTS_INVALID_RESPONSE") {
      throw err;
    }
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      `${provider} TTS returned invalid WAV payload: ${describeError(err)}`,
      {
        provider,
        ...(beatKey !== undefined ? { beatKey } : {}),
        cause: err,
      },
    );
  }
}

type ServerRetryDelay =
  | { readonly kind: "none" }
  | { readonly kind: "wait"; readonly delayMs: number }
  | { readonly kind: "exceedsTimeout" };

function parseRetryAfterHeader(headerValue: string | null, timeoutMs: number): ServerRetryDelay {
  if (headerValue === null) {
    return { kind: "none" };
  }
  const trimmed = headerValue.trim();
  if (trimmed.length === 0) {
    return { kind: "none" };
  }
  const seconds = Number(trimmed);
  if (Number.isFinite(seconds) && seconds >= 0) {
    const delayMs = Math.round(seconds * 1000);
    if (!Number.isFinite(delayMs) || delayMs > timeoutMs) {
      return { kind: "exceedsTimeout" };
    }
    return { kind: "wait", delayMs };
  }
  return { kind: "none" };
}

function parseGeminiRetryInfoDelay(rawBody: string, timeoutMs: number): ServerRetryDelay {
  const trimmed = rawBody.trim();
  if (trimmed.length === 0) {
    return { kind: "none" };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return { kind: "none" };
  }
  if (!isPlainRecord(parsed)) {
    return { kind: "none" };
  }
  const errorObj = getOwnProperty(parsed, "error");
  if (!isPlainRecord(errorObj)) {
    return { kind: "none" };
  }
  const details = getOwnProperty(errorObj, "details");
  if (!Array.isArray(details)) {
    return { kind: "none" };
  }

  for (const item of details) {
    if (!isPlainRecord(item)) {
      continue;
    }
    if (getOwnProperty(item, "@type") !== GEMINI_RETRY_INFO_TYPE_URL) {
      continue;
    }
    const rawDelay = getOwnProperty(item, "retryDelay");
    if (typeof rawDelay !== "string") {
      continue;
    }
    const match = PROTOBUF_DURATION_SEC_RE.exec(rawDelay.trim());
    if (match === null) {
      continue;
    }
    const wholePart = match[1];
    const fracPart = match[2];
    if (wholePart === undefined) {
      continue;
    }
    const seconds = Number(fracPart !== undefined ? `${wholePart}.${fracPart}` : wholePart);
    if (!Number.isFinite(seconds) || seconds < 0) {
      return { kind: "exceedsTimeout" };
    }
    // Google's API gateway floors fractional seconds in whole-second RetryInfo delays
    // (e.g. "23.361s" -> "23s", "0.8s" -> "0s"); pad +1s so retries land after window reset.
    const delayMs =
      fracPart !== undefined
        ? Math.ceil(seconds * 1000)
        : seconds * 1000 + GEMINI_WHOLE_SECOND_RETRY_PAD_MS;
    if (!Number.isFinite(delayMs) || delayMs > timeoutMs) {
      return { kind: "exceedsTimeout" };
    }
    return { kind: "wait", delayMs };
  }

  return { kind: "none" };
}

function resolveServerRetryDelay(
  retryAfterHeader: string | null,
  rawBody: string,
  provider: VoiceSpec["provider"],
  timeoutMs: number,
): ServerRetryDelay {
  const headerDelay = parseRetryAfterHeader(retryAfterHeader, timeoutMs);
  if (headerDelay.kind !== "none") {
    return headerDelay;
  }
  if (provider === "gemini") {
    return parseGeminiRetryInfoDelay(rawBody, timeoutMs);
  }
  return { kind: "none" };
}

function isRetryableStatus(status: number): boolean {
  return status === 408 || status === 429 || (status >= 500 && status <= 599);
}

function extractProviderErrorDetail(
  rawBody: string,
  provider: VoiceSpec["provider"],
  apiKey: string | undefined,
): string {
  const trimmed = rawBody.trim();
  if (trimmed.length === 0) {
    return "empty error body";
  }

  let extracted: string | undefined;
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (isPlainRecord(parsed)) {
      if (provider === "elevenlabs") {
        const detail = getOwnProperty(parsed, "detail");
        if (typeof detail === "string" && detail.trim().length > 0) {
          extracted = detail.trim();
        } else if (isPlainRecord(detail)) {
          const msg = getOwnProperty(detail, "message");
          if (typeof msg === "string" && msg.trim().length > 0) {
            extracted = msg.trim();
          }
        }
      } else {
        const errorObj = getOwnProperty(parsed, "error");
        if (isPlainRecord(errorObj)) {
          const msg = getOwnProperty(errorObj, "message");
          if (typeof msg === "string" && msg.trim().length > 0) {
            extracted = msg.trim();
          }
        }
      }
    }
  } catch {
    // Non-JSON body; fall back to bounded text snippet below.
  }

  const chosen = extracted ?? trimmed;
  const scrubbed = redactSecret(chosen, apiKey);
  return scrubbed.length > MAX_ERROR_SNIPPET_CHARS
    ? `${scrubbed.slice(0, MAX_ERROR_SNIPPET_CHARS)}...`
    : scrubbed;
}

function sleepWithAbort(
  delayMs: number,
  signal: AbortSignal | undefined,
  provider: VoiceSpec["provider"],
  beatKey: string | undefined,
): Promise<void> {
  if (signal?.aborted === true) {
    return Promise.reject(
      new VideoError("TTS_REQUEST_FAILED", `${provider} TTS request aborted by caller`, {
        provider,
        ...(beatKey !== undefined ? { beatKey } : {}),
        cause: signal.reason,
      }),
    );
  }
  if (delayMs <= 0) {
    return Promise.resolve();
  }
  return new Promise<void>((resolveSleep, rejectSleep) => {
    const onAbort = (): void => {
      clearTimeout(timer);
      rejectSleep(
        new VideoError("TTS_REQUEST_FAILED", `${provider} TTS request aborted by caller`, {
          provider,
          ...(beatKey !== undefined ? { beatKey } : {}),
          cause: signal?.reason,
        }),
      );
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", onAbort);
      resolveSleep();
    }, delayMs);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

function isAbortLikeError(err: unknown): boolean {
  if (err instanceof Error) {
    return err.name === "AbortError" || err.name === "TimeoutError";
  }
  return false;
}

interface HttpFetchResult {
  readonly response: Response;
  readonly bodyBytes: Uint8Array;
}

async function fetchWithRetries(params: {
  readonly fetchFn: FetchLike;
  readonly url: string;
  readonly headers: Readonly<Record<string, string>>;
  readonly body: string;
  readonly provider: VoiceSpec["provider"];
  readonly beatKey: string | undefined;
  readonly apiKey: string | undefined;
  readonly timeoutMs: number;
  readonly maxRetries: number;
  readonly retryBaseDelayMs: number;
  readonly signal: AbortSignal | undefined;
}): Promise<HttpFetchResult> {
  const {
    fetchFn,
    url,
    headers,
    body,
    provider,
    beatKey,
    apiKey,
    timeoutMs,
    maxRetries,
    retryBaseDelayMs,
    signal: callerSignal,
  } = params;

  const redactedUrl = redactSecret(url, apiKey);

  for (let attempt = 0; attempt <= maxRetries; attempt += 1) {
    if (isSignalAborted(callerSignal)) {
      throw new VideoError("TTS_REQUEST_FAILED", `${provider} TTS request aborted by caller`, {
        provider,
        ...(beatKey !== undefined ? { beatKey } : {}),
        cause: callerSignal?.reason,
      });
    }

    const timeoutSignal = AbortSignal.timeout(timeoutMs);
    const attemptSignal =
      callerSignal !== undefined ? AbortSignal.any([callerSignal, timeoutSignal]) : timeoutSignal;

    let response: Response;
    let bodyBytes: Uint8Array;
    try {
      response = await fetchFn(url, {
        method: "POST",
        headers,
        body,
        signal: attemptSignal,
      });
      if (!response.ok) {
        const rawErrText = await response.text().catch(() => "");
        if (isRetryableStatus(response.status) && attempt < maxRetries) {
          const serverDelay = resolveServerRetryDelay(
            response.headers.get("retry-after"),
            rawErrText,
            provider,
            timeoutMs,
          );
          if (serverDelay.kind !== "exceedsTimeout") {
            const delay =
              serverDelay.kind === "wait"
                ? serverDelay.delayMs
                : Math.min(timeoutMs, retryBaseDelayMs * 2 ** attempt);
            await sleepWithAbort(delay, callerSignal, provider, beatKey);
            continue;
          }
        }
        const detail = extractProviderErrorDetail(rawErrText, provider, apiKey);
        throw new VideoError(
          "TTS_REQUEST_FAILED",
          `${provider} TTS HTTP ${response.status} from ${redactedUrl}: ${detail}`,
          {
            provider,
            ...(beatKey !== undefined ? { beatKey } : {}),
            status: response.status,
          },
        );
      }
      bodyBytes = new Uint8Array(await response.arrayBuffer());
      return { response, bodyBytes };
    } catch (err: unknown) {
      if (isVideoError(err)) {
        throw err;
      }
      if (isSignalAborted(timeoutSignal)) {
        throw new VideoError(
          "TTS_TIMEOUT",
          `${provider} TTS request timed out after ${timeoutMs} ms (${redactedUrl})`,
          {
            provider,
            ...(beatKey !== undefined ? { beatKey } : {}),
            cause: err,
          },
        );
      }
      if (isSignalAborted(callerSignal)) {
        throw new VideoError("TTS_REQUEST_FAILED", `${provider} TTS request aborted by caller`, {
          provider,
          ...(beatKey !== undefined ? { beatKey } : {}),
          cause: err,
        });
      }
      if (isAbortLikeError(err)) {
        throw new VideoError(
          "TTS_TIMEOUT",
          `${provider} TTS request aborted/timed out (${redactedUrl}): ${redactSecret(describeError(err), apiKey)}`,
          {
            provider,
            ...(beatKey !== undefined ? { beatKey } : {}),
            cause: err,
          },
        );
      }
      if (attempt < maxRetries) {
        const delay = Math.min(timeoutMs, retryBaseDelayMs * 2 ** attempt);
        await sleepWithAbort(delay, callerSignal, provider, beatKey);
        continue;
      }
      throw new VideoError(
        "TTS_REQUEST_FAILED",
        `${provider} TTS network error for ${redactedUrl}: ${redactSecret(describeError(err), apiKey)}`,
        {
          provider,
          ...(beatKey !== undefined ? { beatKey } : {}),
          cause: err,
        },
      );
    }
  }

  throw new VideoError("TTS_REQUEST_FAILED", `${provider} TTS retries exhausted`, {
    provider,
    ...(beatKey !== undefined ? { beatKey } : {}),
  });
}

function parseGeminiPcmParams(
  mimeType: string,
  beatKey: string | undefined,
): { readonly sampleRate: number; readonly channels: 1 | 2 } | undefined {
  const segments = mimeType.split(";");
  const mediaType = (segments[0] ?? "").trim().toLowerCase();
  if (mediaType !== "audio/l16" && mediaType !== "audio/pcm") {
    return undefined;
  }
  let sampleRate = 24_000;
  let channels: 1 | 2 = 1;

  for (let i = 1; i < segments.length; i += 1) {
    const part = (segments[i] ?? "").trim();
    if (part.length === 0) {
      continue;
    }
    const eq = part.indexOf("=");
    if (eq === -1) {
      continue;
    }
    const key = part.slice(0, eq).trim().toLowerCase();
    const val = part.slice(eq + 1).trim();
    if (key === "rate") {
      if (!POSITIVE_INT_RE.test(val)) {
        throw new VideoError(
          "TTS_INVALID_RESPONSE",
          `gemini TTS invalid PCM rate parameter "${val}" in mimeType "${mimeType}"`,
          { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
        );
      }
      const parsedRate = Number(val);
      if (!Number.isSafeInteger(parsedRate) || parsedRate < 8_000 || parsedRate > 192_000) {
        throw new VideoError(
          "TTS_INVALID_RESPONSE",
          `gemini TTS unsupported PCM rate ${parsedRate} in mimeType "${mimeType}"`,
          { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
        );
      }
      sampleRate = parsedRate;
    } else if (key === "channels") {
      if (val !== "1" && val !== "2") {
        throw new VideoError(
          "TTS_INVALID_RESPONSE",
          `gemini TTS unsupported PCM channels "${val}" in mimeType "${mimeType}"`,
          { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
        );
      }
      channels = val === "2" ? 2 : 1;
    }
  }
  return { sampleRate, channels };
}

function decodeStrictBase64(
  raw: string,
  provider: VoiceSpec["provider"],
  beatKey: string | undefined,
): Uint8Array {
  const cleaned = raw.replace(ASCII_WS_RE, "");
  if (cleaned.length === 0 || cleaned.length % 4 !== 0 || !STRICT_BASE64_RE.test(cleaned)) {
    throw new VideoError("TTS_INVALID_RESPONSE", `${provider} TTS returned invalid base64 audio`, {
      provider,
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
  }
  const buf = Buffer.from(cleaned, "base64");
  return new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
}

async function synthesizeGemini(
  text: string,
  voice: Extract<VoiceSpec, { provider: "gemini" }>,
  beatKey: string | undefined,
  opts: ValidatedTtsOptions,
  env: Readonly<Record<string, string | undefined>>,
  fetchFn: FetchLike,
): Promise<TtsSynthesizeResult> {
  const apiKey =
    normalizeNonEmptySecret(opts.apiKey) ?? normalizeNonEmptySecret(env.GEMINI_API_KEY);
  if (apiKey === undefined) {
    throw new VideoError(
      "TTS_AUTH_MISSING",
      "missing Gemini TTS API key (set GEMINI_API_KEY or pass options.apiKey)",
      { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  const model = voice.model ?? DEFAULT_GEMINI_TTS_MODEL;
  const base = opts.apiBaseUrls?.gemini ?? DEFAULT_GEMINI_API_BASE_URL;
  const url = `${base}/v1beta/models/${encodeURIComponent(model)}:generateContent`;

  const part: Record<string, unknown> = { text };
  if (voice.style !== undefined && voice.style.trim().length > 0) {
    part.speechMetadata = { style: voice.style };
  }

  const speechConfig: Record<string, unknown> = {
    voiceConfig: {
      voice: voice.voiceId,
    },
  };
  if (voice.languageCode !== undefined) {
    speechConfig.languageCode = voice.languageCode;
  }

  const body = JSON.stringify({
    contents: [{ parts: [part] }],
    generationConfig: {
      responseModalities: ["AUDIO"],
      speechConfig,
    },
  });

  const { bodyBytes } = await fetchWithRetries({
    fetchFn,
    url,
    headers: {
      "content-type": "application/json",
      "x-goog-api-key": apiKey,
    },
    body,
    provider: "gemini",
    beatKey,
    apiKey,
    timeoutMs: opts.timeoutMs ?? DEFAULT_TTS_TIMEOUT_MS,
    maxRetries: opts.maxRetries ?? DEFAULT_TTS_MAX_RETRIES,
    retryBaseDelayMs: opts.retryBaseDelayMs ?? DEFAULT_TTS_RETRY_BASE_DELAY_MS,
    signal: opts.signal,
  });

  const rawJson = new TextDecoder("utf-8").decode(bodyBytes);
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch (err: unknown) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      `gemini TTS returned non-JSON body: ${describeError(err)}`,
      { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}), cause: err },
    );
  }

  if (!isPlainRecord(parsed)) {
    throw new VideoError("TTS_INVALID_RESPONSE", "gemini TTS response must be a JSON object", {
      provider: "gemini",
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
  }

  const candidates = getOwnProperty(parsed, "candidates");
  if (!Array.isArray(candidates) || candidates.length === 0) {
    throw new VideoError("TTS_INVALID_RESPONSE", "gemini TTS response missing candidates[0]", {
      provider: "gemini",
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
  }

  const firstCandidate: unknown = candidates[0];
  const content = isPlainRecord(firstCandidate)
    ? getOwnProperty(firstCandidate, "content")
    : undefined;
  const parts = isPlainRecord(content) ? getOwnProperty(content, "parts") : undefined;
  if (!Array.isArray(parts)) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      "gemini TTS response missing candidates[0].content.parts",
      { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  let base64Data: string | undefined;
  let mimeType = "";
  for (const item of parts) {
    if (!isPlainRecord(item)) {
      continue;
    }
    const inlineData = getOwnProperty(item, "inlineData");
    if (!isPlainRecord(inlineData)) {
      continue;
    }
    const data = getOwnProperty(inlineData, "data");
    if (typeof data === "string") {
      base64Data = data;
      const rawMime = getOwnProperty(inlineData, "mimeType");
      if (typeof rawMime === "string") {
        mimeType = rawMime;
      }
      break;
    }
  }

  if (base64Data === undefined) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      "gemini TTS response missing inlineData.data audio payload",
      { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  const audioBytes = decodeStrictBase64(base64Data, "gemini", beatKey);
  if (startsWithRiff(audioBytes)) {
    return canonicalizeHttpWav(audioBytes, "gemini", beatKey);
  }

  const pcmParams = parseGeminiPcmParams(mimeType, beatKey);
  if (pcmParams !== undefined) {
    const blockAlign = pcmParams.channels * 2;
    if (audioBytes.byteLength === 0 || audioBytes.byteLength % blockAlign !== 0) {
      throw new VideoError(
        "TTS_INVALID_RESPONSE",
        `gemini TTS returned invalid PCM16 byte length (${audioBytes.byteLength}) for ${pcmParams.channels}ch audio`,
        { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
      );
    }
    const wavBytes = wrapPcm16AsWav(audioBytes, pcmParams.sampleRate, pcmParams.channels);
    const frameCount = audioBytes.byteLength / blockAlign;
    return {
      wavBytes,
      sampleRate: pcmParams.sampleRate,
      channels: pcmParams.channels,
      frameCount,
      durationSec: frameCount / pcmParams.sampleRate,
    };
  }

  throw new VideoError(
    "TTS_INVALID_RESPONSE",
    `gemini TTS returned unsupported audio mimeType "${mimeType || "(missing)"}" without RIFF header`,
    { provider: "gemini", ...(beatKey !== undefined ? { beatKey } : {}) },
  );
}

async function synthesizeElevenLabs(
  text: string,
  voice: Extract<VoiceSpec, { provider: "elevenlabs" }>,
  beatKey: string | undefined,
  previousText: string | undefined,
  nextText: string | undefined,
  opts: ValidatedTtsOptions,
  env: Readonly<Record<string, string | undefined>>,
  fetchFn: FetchLike,
): Promise<TtsSynthesizeResult> {
  const apiKey =
    normalizeNonEmptySecret(opts.apiKey) ?? normalizeNonEmptySecret(env.ELEVENLABS_API_KEY);
  if (apiKey === undefined) {
    throw new VideoError(
      "TTS_AUTH_MISSING",
      "missing ElevenLabs API key (set ELEVENLABS_API_KEY or pass options.apiKey)",
      { provider: "elevenlabs", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  const model = voice.model ?? DEFAULT_ELEVENLABS_TTS_MODEL;
  const base = opts.apiBaseUrls?.elevenlabs ?? DEFAULT_ELEVENLABS_API_BASE_URL;
  const url = `${base}/v1/text-to-speech/${encodeURIComponent(voice.voiceId)}?output_format=pcm_24000`;

  const payload: Record<string, unknown> = {
    text,
    model_id: model,
  };
  if (voice.speed !== undefined) {
    payload.voice_settings = { speed: voice.speed };
  }
  if (voice.continuity === true) {
    if (previousText !== undefined) {
      payload.previous_text = previousText;
    }
    if (nextText !== undefined) {
      payload.next_text = nextText;
    }
  }

  const { response, bodyBytes } = await fetchWithRetries({
    fetchFn,
    url,
    headers: {
      "content-type": "application/json",
      "xi-api-key": apiKey,
    },
    body: JSON.stringify(payload),
    provider: "elevenlabs",
    beatKey,
    apiKey,
    timeoutMs: opts.timeoutMs ?? DEFAULT_TTS_TIMEOUT_MS,
    maxRetries: opts.maxRetries ?? DEFAULT_TTS_MAX_RETRIES,
    retryBaseDelayMs: opts.retryBaseDelayMs ?? DEFAULT_TTS_RETRY_BASE_DELAY_MS,
    signal: opts.signal,
  });

  if (isTextOrJsonContentType(response.headers.get("content-type"))) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      `elevenlabs TTS returned unexpected content-type "${response.headers.get("content-type") ?? ""}"`,
      { provider: "elevenlabs", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  if (bodyBytes.byteLength === 0) {
    throw new VideoError("TTS_INVALID_RESPONSE", "elevenlabs TTS returned empty audio body", {
      provider: "elevenlabs",
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
  }

  if (startsWithRiff(bodyBytes)) {
    return canonicalizeHttpWav(bodyBytes, "elevenlabs", beatKey);
  }

  if (bodyBytes.byteLength % 2 !== 0) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      `elevenlabs TTS returned odd PCM16 byte length (${bodyBytes.byteLength})`,
      { provider: "elevenlabs", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  const wavBytes = wrapPcm16AsWav(bodyBytes, 24_000, 1);
  const frameCount = bodyBytes.byteLength / 2;
  return {
    wavBytes,
    sampleRate: 24_000,
    channels: 1,
    frameCount,
    durationSec: frameCount / 24_000,
  };
}

async function synthesizeOpenAi(
  text: string,
  voice: Extract<VoiceSpec, { provider: "openai" }>,
  beatKey: string | undefined,
  opts: ValidatedTtsOptions,
  env: Readonly<Record<string, string | undefined>>,
  fetchFn: FetchLike,
): Promise<TtsSynthesizeResult> {
  const { url: parsedBase, normalized: normalizedBase } = normalizeHttpBaseUrl(
    voice.baseUrl ?? DEFAULT_OPENAI_BASE_URL,
    "voice.baseUrl",
  );

  const explicitKey = normalizeNonEmptySecret(opts.apiKey);
  const envKey = normalizeNonEmptySecret(env.OPENAI_API_KEY);
  const hostLower = parsedBase.hostname.toLowerCase();

  let apiKey: string | undefined;
  if (hostLower === "api.openai.com") {
    apiKey = explicitKey ?? envKey;
    if (apiKey === undefined) {
      throw new VideoError(
        "TTS_AUTH_MISSING",
        "missing OpenAI API key (set OPENAI_API_KEY or pass options.apiKey)",
        { provider: "openai", ...(beatKey !== undefined ? { beatKey } : {}) },
      );
    }
  } else if (isLoopbackHost(hostLower) || parsedBase.protocol === "http:") {
    // Never auto-forward env.OPENAI_API_KEY to loopback or plaintext http: hosts.
    apiKey = explicitKey;
  } else {
    apiKey = explicitKey ?? envKey;
  }

  const model = voice.model ?? DEFAULT_OPENAI_TTS_MODEL;
  const url = `${normalizedBase}/audio/speech`;
  const payload: Record<string, unknown> = {
    model,
    voice: voice.voiceId,
    input: text,
    response_format: "wav",
  };
  if (voice.speed !== undefined) {
    payload.speed = voice.speed;
  }
  if (voice.instructions !== undefined) {
    payload.instructions = voice.instructions;
  }

  const headers: Record<string, string> = {
    "content-type": "application/json",
  };
  if (apiKey !== undefined) {
    headers.authorization = `Bearer ${apiKey}`;
  }

  const { response, bodyBytes } = await fetchWithRetries({
    fetchFn,
    url,
    headers,
    body: JSON.stringify(payload),
    provider: "openai",
    beatKey,
    apiKey,
    timeoutMs: opts.timeoutMs ?? DEFAULT_TTS_TIMEOUT_MS,
    maxRetries: opts.maxRetries ?? DEFAULT_TTS_MAX_RETRIES,
    retryBaseDelayMs: opts.retryBaseDelayMs ?? DEFAULT_TTS_RETRY_BASE_DELAY_MS,
    signal: opts.signal,
  });

  if (isTextOrJsonContentType(response.headers.get("content-type"))) {
    throw new VideoError(
      "TTS_INVALID_RESPONSE",
      `openai TTS returned unexpected content-type "${response.headers.get("content-type") ?? ""}"`,
      { provider: "openai", ...(beatKey !== undefined ? { beatKey } : {}) },
    );
  }

  if (bodyBytes.byteLength === 0) {
    throw new VideoError("TTS_INVALID_RESPONSE", "openai TTS returned empty audio body", {
      provider: "openai",
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
  }

  return canonicalizeHttpWav(bodyBytes, "openai", beatKey);
}

async function readPrerecordedWav(params: {
  readonly resolvedPath: string;
  readonly provider: VoiceSpec["provider"];
  readonly beatKey: string | undefined;
}): Promise<TtsSynthesizeResult> {
  let rawBytes: Uint8Array;
  try {
    const buf = await readFile(params.resolvedPath);
    rawBytes = new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
  } catch (err: unknown) {
    throw new VideoError(
      "AUDIO_FILE_NOT_FOUND",
      `pre-recorded audio file not found or unreadable at "${params.resolvedPath}": ${describeError(err)}`,
      {
        provider: params.provider,
        ...(params.beatKey !== undefined ? { beatKey: params.beatKey } : {}),
        cause: err,
      },
    );
  }

  let parsed: ReturnType<typeof parseWav>;
  try {
    parsed = parseWav(rawBytes, { allowStreamingSentinel: false });
  } catch (err: unknown) {
    if (isVideoError(err) && err.code === "INVALID_WAV") {
      throw new VideoError(
        "INVALID_WAV",
        `invalid pre-recorded WAV file "${params.resolvedPath}": ${err.message}`,
        {
          provider: params.provider,
          ...(params.beatKey !== undefined ? { beatKey: params.beatKey } : {}),
          cause: err,
        },
      );
    }
    throw err;
  }

  const wavBytes = encodeWavPcm16(parsed.samples, parsed.sampleRate, parsed.channels);
  return {
    wavBytes,
    sampleRate: parsed.sampleRate,
    channels: parsed.channels,
    frameCount: parsed.frameCount,
    durationSec: parsed.durationSec,
  };
}

/**
 * Synthesizes (or loads from disk for `prerecorded`/`audioFile`) a single beat into a canonical
 * 44-byte RIFF/WAVE PCM16 buffer.
 */
export async function synthesizeBeat(
  request: TtsSynthesizeRequest,
  options?: TtsSynthesizeOptions,
): Promise<TtsSynthesizeResult> {
  if (!isPlainRecord(request)) {
    throw new F10Error("INVALID_VALUE", "synthesizeBeat request must be a plain object");
  }
  assertAllowedKeys(request, REQUEST_KEYS, "TtsSynthesizeRequest");

  const rawText = getOwnProperty(request, "text");
  if (typeof rawText !== "string") {
    throw new F10Error("INVALID_VALUE", "TtsSynthesizeRequest.text must be a string");
  }
  const voice = normalizeVoiceSpec(getOwnProperty(request, "voice"), "request.voice");
  const beatKey = assertOptionalString(getOwnProperty(request, "beatKey"), "request.beatKey");
  const audioFile = assertOptionalString(getOwnProperty(request, "audioFile"), "request.audioFile");
  const previousText = assertOptionalString(
    getOwnProperty(request, "previousText"),
    "request.previousText",
  );
  const nextText = assertOptionalString(getOwnProperty(request, "nextText"), "request.nextText");

  const opts = validateTtsOptions(options, "synthesizeBeat options");
  const effectiveBaseDir = resolve(opts.baseDir ?? process.cwd());

  if (audioFile !== undefined) {
    const resolvedPath = resolvePrerecordedAudioPath({
      baseDir: effectiveBaseDir,
      audioFile,
    });
    return readPrerecordedWav({ resolvedPath, provider: voice.provider, beatKey });
  }

  if (voice.provider === "prerecorded") {
    const resolvedPath = resolvePrerecordedAudioPath({
      baseDir: effectiveBaseDir,
      ...(voice.baseDir !== undefined ? { voiceBaseDir: voice.baseDir } : {}),
      ...(beatKey !== undefined ? { beatKey } : {}),
    });
    return readPrerecordedWav({ resolvedPath, provider: "prerecorded", beatKey });
  }

  if (rawText.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `TTS synthesis text for ${voice.provider} must not be empty`,
    );
  }

  const fetchFn: FetchLike = opts.fetch ?? globalThis.fetch;
  const env: Readonly<Record<string, string | undefined>> = opts.env ?? process.env;

  switch (voice.provider) {
    case "gemini":
      return synthesizeGemini(rawText, voice, beatKey, opts, env, fetchFn);
    case "elevenlabs":
      return synthesizeElevenLabs(
        rawText,
        voice,
        beatKey,
        previousText,
        nextText,
        opts,
        env,
        fetchFn,
      );
    case "openai":
      return synthesizeOpenAi(rawText, voice, beatKey, opts, env, fetchFn);
    default: {
      const unreachable: never = voice;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected VoiceSpec provider: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}

function mergeTtsOptions(
  defaults: ValidatedTtsOptions,
  overrides: ValidatedTtsOptions,
): TtsSynthesizeOptions {
  const signal =
    defaults.signal !== undefined && overrides.signal !== undefined
      ? AbortSignal.any([defaults.signal, overrides.signal])
      : (overrides.signal ?? defaults.signal);

  const geminiBase = overrides.apiBaseUrls?.gemini ?? defaults.apiBaseUrls?.gemini;
  const elevenBase = overrides.apiBaseUrls?.elevenlabs ?? defaults.apiBaseUrls?.elevenlabs;
  const apiBaseUrls =
    geminiBase !== undefined || elevenBase !== undefined
      ? {
          ...(geminiBase !== undefined ? { gemini: geminiBase } : {}),
          ...(elevenBase !== undefined ? { elevenlabs: elevenBase } : {}),
        }
      : undefined;

  return {
    ...(overrides.fetch !== undefined
      ? { fetch: overrides.fetch }
      : defaults.fetch !== undefined
        ? { fetch: defaults.fetch }
        : {}),
    ...(overrides.apiKey !== undefined
      ? { apiKey: overrides.apiKey }
      : defaults.apiKey !== undefined
        ? { apiKey: defaults.apiKey }
        : {}),
    ...(overrides.env !== undefined
      ? { env: overrides.env }
      : defaults.env !== undefined
        ? { env: defaults.env }
        : {}),
    ...(overrides.baseDir !== undefined
      ? { baseDir: overrides.baseDir }
      : defaults.baseDir !== undefined
        ? { baseDir: defaults.baseDir }
        : {}),
    ...(overrides.timeoutMs !== undefined
      ? { timeoutMs: overrides.timeoutMs }
      : defaults.timeoutMs !== undefined
        ? { timeoutMs: defaults.timeoutMs }
        : {}),
    ...(overrides.maxRetries !== undefined
      ? { maxRetries: overrides.maxRetries }
      : defaults.maxRetries !== undefined
        ? { maxRetries: defaults.maxRetries }
        : {}),
    ...(overrides.retryBaseDelayMs !== undefined
      ? { retryBaseDelayMs: overrides.retryBaseDelayMs }
      : defaults.retryBaseDelayMs !== undefined
        ? { retryBaseDelayMs: defaults.retryBaseDelayMs }
        : {}),
    ...(signal !== undefined ? { signal } : {}),
    ...(apiBaseUrls !== undefined ? { apiBaseUrls } : {}),
  };
}

/**
 * Creates a reusable `TtsSynthesizer` bound to validated default options (`fetch`, `env`, `apiKey`,
 * `baseDir`, timeouts, retries, `signal`, `apiBaseUrls`).
 */
export function createDefaultTtsSynthesizer(defaults?: TtsSynthesizeOptions): TtsSynthesizer {
  const validatedDefaults = validateTtsOptions(defaults, "createDefaultTtsSynthesizer defaults");
  return {
    synthesize(
      request: TtsSynthesizeRequest,
      options?: TtsSynthesizeOptions,
    ): Promise<TtsSynthesizeResult> {
      const validatedOverrides = validateTtsOptions(options, "synthesize options");
      return synthesizeBeat(request, mergeTtsOptions(validatedDefaults, validatedOverrides));
    },
  };
}
