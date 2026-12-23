/**
 * Portable FFmpeg BT.709 H.264/AAC CFR MP4 muxer (`openFfmpegMuxSession`) streaming raw RGBA8
 * frames over `pipe:0` with backpressure, static-hold `repeatCount` duplication, `EPIPE`-safe
 * error preservation, and `AbortSignal` teardown.
 */

import { spawn } from "node:child_process";

import { F10Error, describeError, formatUnknownValue } from "../../errors.js";
import { VideoError, getErrnoCode, isSignalAborted } from "./errors.js";

export type VideoQuality = "final" | "draft";

export const BT709_VIDEO_FILTER =
  "scale=in_range=full:out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv";

const MAX_STDERR_BUFFER_CHARS = 16 * 1024;
const MAX_STDERR_SNIPPET_CHARS = 512;
const STDIN_FAILURE_GRACE_MS = 1_000;
const SIGKILL_FALLBACK_MS = 2_000;

/** @internal */
export interface FfmpegMuxOptions {
  readonly widthPx: number;
  readonly heightPx: number;
  readonly fps: number;
  readonly audioWavPath: string;
  readonly outputMp4Path: string;
  readonly quality: VideoQuality;
  readonly ffmpegPath: string;
  readonly signal?: AbortSignal;
}

/** @internal */
export interface FfmpegMuxSession {
  readonly abortSignal: AbortSignal;
  writeFrame(rgba: Uint8Array, repeatCount: number): Promise<void>;
  finish(): Promise<void>;
  abort(): Promise<void>;
}

type ChildOutcome =
  | { readonly kind: "ok" }
  | { readonly kind: "error"; readonly error: VideoError };

function trimStderrSnippet(stderr: string): string {
  const trimmed = stderr.trim();
  if (trimmed.length <= MAX_STDERR_SNIPPET_CHARS) {
    return trimmed;
  }
  return `...${trimmed.slice(trimmed.length - MAX_STDERR_SNIPPET_CHARS)}`;
}

function assertValidMuxOptions(options: FfmpegMuxOptions): void {
  if (
    typeof options.widthPx !== "number" ||
    !Number.isSafeInteger(options.widthPx) ||
    options.widthPx < 2 ||
    options.widthPx % 2 !== 0
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `mux widthPx must be a positive even integer >= 2 (got ${formatUnknownValue(options.widthPx)})`,
    );
  }
  if (
    typeof options.heightPx !== "number" ||
    !Number.isSafeInteger(options.heightPx) ||
    options.heightPx < 2 ||
    options.heightPx % 2 !== 0
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `mux heightPx must be a positive even integer >= 2 (got ${formatUnknownValue(options.heightPx)})`,
    );
  }
  if (typeof options.fps !== "number" || !Number.isSafeInteger(options.fps) || options.fps < 1) {
    throw new F10Error(
      "INVALID_VALUE",
      `mux fps must be an integer >= 1 (got ${formatUnknownValue(options.fps)})`,
    );
  }
  if (options.quality !== "final" && options.quality !== "draft") {
    throw new F10Error(
      "INVALID_VALUE",
      `mux quality must be "final" or "draft" (got ${formatUnknownValue(options.quality)})`,
    );
  }
  if (typeof options.audioWavPath !== "string" || options.audioWavPath.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "mux audioWavPath must be a non-empty string");
  }
  if (typeof options.outputMp4Path !== "string" || options.outputMp4Path.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "mux outputMp4Path must be a non-empty string");
  }
  if (typeof options.ffmpegPath !== "string" || options.ffmpegPath.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "mux ffmpegPath must be a non-empty string");
  }
  if (options.signal !== undefined && !(options.signal instanceof AbortSignal)) {
    throw new F10Error("INVALID_VALUE", "mux signal must be an AbortSignal");
  }
}

/**
 * Builds deterministic FFmpeg CLI arguments for portable BT.709 H.264/AAC CFR MP4 muxing.
 *
 * Intentionally omits `-shortest` because `masterNarrationAudio()` already produces an exact
 * timeline-length 48 kHz stereo WAV, avoiding frame drops or audio truncation on 0.5-sample
 * rounding boundaries.
 *
 * @internal
 */
export function buildFfmpegMuxArgs(options: FfmpegMuxOptions): readonly string[] {
  assertValidMuxOptions(options);

  let videoCodecArgs: readonly string[];
  switch (options.quality) {
    case "final": {
      // H.264 Level 4.1 limits (ITU-T H.264 Table A-1 & Annex A.3.1): <= 256 MB per axis
      // (4,096 px), <= 8,192 macroblocks/frame, and <= 245,760 MB/s. Pin `-level 4.1` within
      // those limits for broad hardware compatibility, and omit it for higher dimensions or
      // framerates (e.g. 1080p60, 4K30, 4200x300) so libx264 selects a compliant level.
      const mbWidth = Math.ceil(options.widthPx / 16);
      const mbHeight = Math.ceil(options.heightPx / 16);
      const macroblocksPerFrame = mbWidth * mbHeight;
      const fitsLevel41 =
        mbWidth <= 256 &&
        mbHeight <= 256 &&
        macroblocksPerFrame <= 8_192 &&
        macroblocksPerFrame * options.fps <= 245_760;
      videoCodecArgs = [
        "-c:v",
        "libx264",
        "-profile:v",
        "high",
        ...(fitsLevel41 ? ["-level", "4.1"] : []),
        "-crf",
        "18",
        "-preset",
        "medium",
      ];
      break;
    }
    case "draft":
      videoCodecArgs = ["-c:v", "libx264", "-preset", "ultrafast", "-crf", "23"];
      break;
    default: {
      const unreachable: never = options.quality;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected VideoQuality: ${formatUnknownValue(unreachable)}`,
      );
    }
  }

  return [
    "-y",
    "-hide_banner",
    "-loglevel",
    "error",
    "-nostats",
    "-f",
    "rawvideo",
    "-pix_fmt",
    "rgba",
    "-s:v",
    `${options.widthPx}x${options.heightPx}`,
    "-framerate",
    String(options.fps),
    "-i",
    "pipe:0",
    "-i",
    options.audioWavPath,
    "-vf",
    BT709_VIDEO_FILTER,
    ...videoCodecArgs,
    "-c:a",
    "aac",
    "-b:a",
    "192k",
    "-ar",
    "48000",
    "-ac",
    "2",
    "-map",
    "0:v:0",
    "-map",
    "1:a:0",
    "-movflags",
    "+faststart",
    "-f",
    "mp4",
    options.outputMp4Path,
  ];
}

/**
 * Spawns FFmpeg for raw RGBA8 stdin streaming + 48 kHz stereo WAV muxing into a `+faststart`
 * BT.709 CFR MP4 container.
 *
 * @internal
 */
export function openFfmpegMuxSession(options: FfmpegMuxOptions): FfmpegMuxSession {
  const args = buildFfmpegMuxArgs(options);

  if (options.signal?.aborted === true) {
    throw new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
      cause: options.signal.reason,
    });
  }

  const expectedFrameBytes = options.widthPx * options.heightPx * 4;
  const abortController = new AbortController();

  const triggerMuxAbort = (reason: unknown): void => {
    if (!abortController.signal.aborted) {
      abortController.abort(reason);
    }
  };

  const child = spawn(options.ffmpegPath, args, {
    stdio: ["pipe", "ignore", "pipe"],
  });

  let stderrTail = "";
  let stdinError: Error | null = null;
  let stdinClosed = false;
  let finishing = false;
  let callerAborted = false;
  let explicitAborted = false;
  let childOutcome: ChildOutcome | null = null;
  let killTimer: ReturnType<typeof setTimeout> | null = null;
  let stdinGraceTimer: ReturnType<typeof setTimeout> | null = null;

  let resolveChildSettled!: (outcome: ChildOutcome) => void;
  const childSettledPromise = new Promise<ChildOutcome>((res) => {
    resolveChildSettled = res;
  });

  const clearTimers = (): void => {
    if (killTimer !== null) {
      clearTimeout(killTimer);
      killTimer = null;
    }
    if (stdinGraceTimer !== null) {
      clearTimeout(stdinGraceTimer);
      stdinGraceTimer = null;
    }
  };

  const sendTermination = (): void => {
    if (childOutcome !== null) {
      return;
    }
    try {
      child.stdin.destroy();
    } catch {
      // Ignore already-destroyed stdin.
    }
    try {
      child.kill("SIGTERM");
    } catch {
      // Ignore ESRCH if child exited concurrently.
    }
    if (killTimer === null) {
      killTimer = setTimeout(() => {
        killTimer = null;
        if (childOutcome === null) {
          try {
            child.kill("SIGKILL");
          } catch {
            // Ignore ESRCH if child exited concurrently.
          }
        }
      }, SIGKILL_FALLBACK_MS);
      killTimer.unref();
    }
  };

  const scheduleStdinGraceTermination = (): void => {
    if (childOutcome !== null || stdinGraceTimer !== null) {
      return;
    }
    stdinGraceTimer = setTimeout(() => {
      stdinGraceTimer = null;
      if (childOutcome === null) {
        sendTermination();
      }
    }, STDIN_FAILURE_GRACE_MS);
    stdinGraceTimer.unref();
  };

  const onCallerAbort = (): void => {
    callerAborted = true;
    const err = new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
      cause: options.signal?.reason,
    });
    triggerMuxAbort(err);
    sendTermination();
  };

  options.signal?.addEventListener("abort", onCallerAbort, { once: true });

  const settleChild = (outcome: ChildOutcome): void => {
    if (childOutcome !== null) {
      return;
    }
    childOutcome = outcome;
    clearTimers();
    options.signal?.removeEventListener("abort", onCallerAbort);
    if (outcome.kind === "error") {
      triggerMuxAbort(outcome.error);
    }
    resolveChildSettled(outcome);
  };

  // Attach stdin error listener synchronously after spawn so EPIPE never throws uncaught errors.
  child.stdin.on("error", (err: Error) => {
    if (stdinError === null) {
      stdinError = err;
    }
    triggerMuxAbort(err);
    scheduleStdinGraceTermination();
  });

  child.stdin.on("close", () => {
    stdinClosed = true;
    if (!finishing && childOutcome === null) {
      triggerMuxAbort(new Error("ffmpeg stdin closed before muxing completed"));
      scheduleStdinGraceTermination();
    }
  });

  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk: string) => {
    stderrTail += chunk;
    if (stderrTail.length > MAX_STDERR_BUFFER_CHARS) {
      stderrTail = stderrTail.slice(stderrTail.length - MAX_STDERR_BUFFER_CHARS);
    }
  });

  child.once("error", (err: Error) => {
    if (callerAborted || isSignalAborted(options.signal)) {
      settleChild({
        kind: "error",
        error: new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
          cause: options.signal?.reason,
        }),
      });
      return;
    }
    if (getErrnoCode(err) === "ENOENT") {
      settleChild({
        kind: "error",
        error: new VideoError(
          "FFMPEG_NOT_FOUND",
          `ffmpeg executable not found at "${options.ffmpegPath}"`,
          { cause: err },
        ),
      });
      return;
    }
    settleChild({
      kind: "error",
      error: new VideoError(
        "FFMPEG_FAILED",
        `failed to spawn ffmpeg at "${options.ffmpegPath}": ${describeError(err)}`,
        { cause: err },
      ),
    });
  });

  child.once("close", (code, termSignal) => {
    if (callerAborted || options.signal?.aborted === true) {
      settleChild({
        kind: "error",
        error: new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
          ...(typeof code === "number" ? { exitCode: code } : {}),
          cause: options.signal?.reason,
        }),
      });
      return;
    }

    if (explicitAborted) {
      settleChild({
        kind: "error",
        error: new VideoError(
          "FFMPEG_FAILED",
          "ffmpeg muxing aborted",
          typeof code === "number" ? { exitCode: code } : undefined,
        ),
      });
      return;
    }

    if (code !== 0) {
      const snippet = trimStderrSnippet(stderrTail);
      const reason =
        code !== null ? `exit code ${code}` : `terminated by signal ${String(termSignal)}`;
      settleChild({
        kind: "error",
        error: new VideoError(
          "FFMPEG_FAILED",
          `ffmpeg muxing failed (${reason})${snippet.length > 0 ? `: ${snippet}` : ""}`,
          typeof code === "number" ? { exitCode: code } : undefined,
        ),
      });
      return;
    }

    if (!finishing) {
      const snippet = trimStderrSnippet(stderrTail);
      settleChild({
        kind: "error",
        error: new VideoError(
          "FFMPEG_FAILED",
          `ffmpeg exited prematurely with exit code 0 before muxing completed${snippet.length > 0 ? `: ${snippet}` : ""}`,
          {
            exitCode: 0,
            ...(stdinError !== null ? { cause: stdinError } : {}),
          },
        ),
      });
      return;
    }

    if (stdinError !== null) {
      const snippet = trimStderrSnippet(stderrTail);
      settleChild({
        kind: "error",
        error: new VideoError(
          "FFMPEG_FAILED",
          `ffmpeg stdin closed unexpectedly before muxing completed: ${describeError(stdinError)}${snippet.length > 0 ? ` (${snippet})` : ""}`,
          { exitCode: 0, cause: stdinError },
        ),
      });
      return;
    }

    settleChild({ kind: "ok" });
  });

  const awaitChildFailureAfterStdinError = async (fallbackErr: Error | null): Promise<never> => {
    triggerMuxAbort(fallbackErr ?? new Error("ffmpeg stdin closed unexpectedly"));
    scheduleStdinGraceTermination();

    const outcome = childOutcome ?? (await childSettledPromise);
    if (outcome.kind === "error") {
      throw outcome.error;
    }
    const snippet = trimStderrSnippet(stderrTail);
    const detail = fallbackErr !== null ? `: ${describeError(fallbackErr)}` : "";
    const stderrSuffix = snippet.length > 0 ? ` (${snippet})` : "";
    throw new VideoError(
      "FFMPEG_FAILED",
      `ffmpeg stdin closed unexpectedly${detail}${stderrSuffix}`,
      fallbackErr !== null ? { cause: fallbackErr } : undefined,
    );
  };

  const waitForDrain = (): Promise<void> =>
    new Promise<void>((resolveDrain, rejectDrain) => {
      if (childOutcome !== null || stdinError !== null || stdinClosed) {
        resolveDrain();
        return;
      }
      if (options.signal?.aborted === true) {
        rejectDrain(
          new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
            cause: options.signal.reason,
          }),
        );
        return;
      }

      let done = false;
      const cleanup = (): void => {
        child.stdin.off("drain", onWake);
        child.stdin.off("error", onWake);
        child.stdin.off("close", onWake);
        child.off("error", onWake);
        child.off("close", onWake);
        options.signal?.removeEventListener("abort", onDrainAbort);
      };

      const onWake = (): void => {
        if (done) {
          return;
        }
        done = true;
        cleanup();
        resolveDrain();
      };

      const onDrainAbort = (): void => {
        if (done) {
          return;
        }
        done = true;
        cleanup();
        rejectDrain(
          new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
            cause: options.signal?.reason,
          }),
        );
      };

      child.stdin.once("drain", onWake);
      child.stdin.once("error", onWake);
      child.stdin.once("close", onWake);
      child.once("error", onWake);
      child.once("close", onWake);
      options.signal?.addEventListener("abort", onDrainAbort, { once: true });
    });

  return {
    abortSignal: abortController.signal,

    async writeFrame(rgba: Uint8Array, repeatCount: number): Promise<void> {
      if (!(rgba instanceof Uint8Array)) {
        throw new F10Error("INVALID_VALUE", "writeFrame rgba must be a Uint8Array");
      }
      if (rgba.byteLength !== expectedFrameBytes) {
        throw new F10Error(
          "INVALID_VALUE",
          `writeFrame rgba length ${rgba.byteLength} does not match expected ${options.widthPx}x${options.heightPx}x4 (${expectedFrameBytes} bytes)`,
        );
      }
      if (
        typeof repeatCount !== "number" ||
        !Number.isSafeInteger(repeatCount) ||
        repeatCount < 1
      ) {
        throw new F10Error(
          "INVALID_VALUE",
          `writeFrame repeatCount must be an integer >= 1 (got ${formatUnknownValue(repeatCount)})`,
        );
      }
      if (isSignalAborted(options.signal)) {
        throw new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
          cause: options.signal?.reason,
        });
      }
      if (finishing || explicitAborted) {
        throw new VideoError("FFMPEG_FAILED", "cannot write frames after mux session closed");
      }

      for (let i = 0; i < repeatCount; i += 1) {
        if (isSignalAborted(options.signal)) {
          throw new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
            cause: options.signal?.reason,
          });
        }
        if (childOutcome !== null || stdinError !== null || stdinClosed) {
          await awaitChildFailureAfterStdinError(stdinError);
        }

        let canContinue = true;
        try {
          canContinue = child.stdin.write(rgba);
        } catch (err: unknown) {
          const wrapped =
            err instanceof Error ? err : new Error(describeError(err), { cause: err });
          await awaitChildFailureAfterStdinError(wrapped);
        }

        if (!canContinue) {
          await waitForDrain();
          if (childOutcome !== null || stdinError !== null || stdinClosed) {
            await awaitChildFailureAfterStdinError(stdinError);
          }
        }
      }
    },

    async finish(): Promise<void> {
      if (callerAborted || isSignalAborted(options.signal)) {
        const outcome = childOutcome ?? (await childSettledPromise);
        if (outcome.kind === "error") {
          throw outcome.error;
        }
        throw new VideoError("VIDEO_ABORTED", "ffmpeg muxing aborted by caller", {
          cause: options.signal?.reason,
        });
      }
      if (explicitAborted) {
        throw new VideoError("FFMPEG_FAILED", "ffmpeg muxing aborted");
      }
      if (childOutcome !== null) {
        if (childOutcome.kind === "error") {
          throw childOutcome.error;
        }
        if (finishing) {
          return;
        }
      }
      if (!finishing && (stdinError !== null || stdinClosed || abortController.signal.aborted)) {
        await awaitChildFailureAfterStdinError(stdinError);
      }

      finishing = true;
      if (!stdinClosed && !child.stdin.writableEnded) {
        try {
          child.stdin.end();
        } catch {
          // Handled via stdinError / childSettledPromise.
        }
      }

      const outcome = await childSettledPromise;
      if (outcome.kind === "error") {
        throw outcome.error;
      }
    },

    async abort(): Promise<void> {
      explicitAborted = true;
      triggerMuxAbort(new VideoError("FFMPEG_FAILED", "ffmpeg muxing aborted"));
      if (childOutcome !== null) {
        return;
      }
      sendTermination();
      await childSettledPromise;
    },
  };
}
