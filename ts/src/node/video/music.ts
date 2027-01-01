/**
 * FFmpeg-free background music pre-flight readability verification (`assertMusicFileReadable`).
 *
 * Kept strictly separate from `audio.ts` (`node:child_process`) so `check.js` and `bin.js`
 * stay 100% FFmpeg-free and worker-free.
 */

import { access, constants, stat } from "node:fs/promises";

import { describeError } from "../../errors.js";
import { VideoError, isSignalAborted, isVideoError } from "./errors.js";
import type { AbortSignalLike } from "./types.js";

/**
 * Verifies that a resolved background music path exists as a regular readable file without
 * spawning FFmpeg, throwing `VideoError("AUDIO_FILE_NOT_FOUND")` on missing, non-file, or
 * unreadable paths (and `VideoError("VIDEO_ABORTED")` when `signal` is aborted).
 *
 * @internal
 */
export async function assertMusicFileReadable(
  filePath: string,
  signal?: AbortSignalLike,
): Promise<void> {
  if (isSignalAborted(signal)) {
    throw new VideoError("VIDEO_ABORTED", "music file readability check aborted by caller", {
      cause: signal?.reason,
    });
  }
  try {
    const info = await stat(filePath);
    if (isSignalAborted(signal)) {
      throw new VideoError("VIDEO_ABORTED", "music file readability check aborted by caller", {
        cause: signal?.reason,
      });
    }
    if (!info.isFile()) {
      throw new VideoError(
        "AUDIO_FILE_NOT_FOUND",
        `background music path is not a regular file: "${filePath}"`,
      );
    }
    await access(filePath, constants.R_OK);
    if (isSignalAborted(signal)) {
      throw new VideoError("VIDEO_ABORTED", "music file readability check aborted by caller", {
        cause: signal?.reason,
      });
    }
  } catch (err: unknown) {
    if (isVideoError(err)) {
      throw err;
    }
    if (isSignalAborted(signal)) {
      throw new VideoError("VIDEO_ABORTED", "music file readability check aborted by caller", {
        cause: signal?.reason,
      });
    }
    throw new VideoError(
      "AUDIO_FILE_NOT_FOUND",
      `background music file not found or unreadable: "${filePath}" (${describeError(err)})`,
      { cause: err },
    );
  }
}
