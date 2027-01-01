/**
 * Shared FFmpeg stderr snippet formatting and SIGTERM -> SIGKILL child-process teardown helper.
 *
 * Strictly FFmpeg-only (`audio.ts`, `mux.ts`) and kept separate from `check.ts` and `bin.ts`.
 * Uses a structural `KillableChild` interface so generated `.d.ts` files stay free of ambient
 * `@types/node` globals.
 *
 * @internal
 */

export const MAX_STDERR_SNIPPET_CHARS = 512;
export const FFMPEG_SIGKILL_FALLBACK_MS = 2_000;

export interface KillableChild {
  kill(signal?: "SIGTERM" | "SIGKILL"): boolean;
}

export interface FfmpegTeardownController {
  terminate(): void;
  cancel(): void;
}

export function trimStderrSnippet(stderr: string): string {
  const trimmed = stderr.trim();
  if (trimmed.length <= MAX_STDERR_SNIPPET_CHARS) {
    return trimmed;
  }
  return `...${trimmed.slice(trimmed.length - MAX_STDERR_SNIPPET_CHARS)}`;
}

export function createFfmpegTeardown(
  child: KillableChild,
  isSettled: () => boolean,
  options?: {
    readonly beforeSigterm?: () => void;
    readonly sigkillFallbackMs?: number;
  },
): FfmpegTeardownController {
  const sigkillFallbackMs = options?.sigkillFallbackMs ?? FFMPEG_SIGKILL_FALLBACK_MS;
  let sigkillTimer: ReturnType<typeof setTimeout> | undefined;

  const cancel = (): void => {
    if (sigkillTimer !== undefined) {
      clearTimeout(sigkillTimer);
      sigkillTimer = undefined;
    }
  };

  const terminate = (): void => {
    if (isSettled()) {
      return;
    }
    if (options?.beforeSigterm !== undefined) {
      try {
        options.beforeSigterm();
      } catch {
        // Ignore best-effort pre-SIGTERM teardown errors (e.g. already-destroyed stdin).
      }
    }
    try {
      child.kill("SIGTERM");
    } catch {
      // Ignore ESRCH if child exited concurrently.
    }
    if (sigkillTimer === undefined) {
      sigkillTimer = setTimeout(() => {
        sigkillTimer = undefined;
        if (!isSettled()) {
          try {
            child.kill("SIGKILL");
          } catch {
            // Ignore ESRCH if child exited concurrently.
          }
        }
      }, sigkillFallbackMs);
      sigkillTimer.unref();
    }
  };

  return { terminate, cancel };
}
